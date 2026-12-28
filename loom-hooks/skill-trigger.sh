#!/usr/bin/env python3
"""Suggest skills from prompt keywords and Loom's shared project discovery.

One line per qualifying skill names its installed SKILL.md path; --codex reads
the Codex tree instead of the Claude one, and --agy the agy tree under
~/.gemini/config, whose catalog sits one level up in ~/.gemini.
Project discovery is bounded and delegated to loom hook project-types.
The hook is advisory: unavailable discovery never blocks a user prompt.

A skill qualifies on a phrase, two independent single-word hits, or one
name-matching hit beside its own repository marker. Detection also adds one
tie-breaking point; a marker alone never qualifies a suggestion.
"""

import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone
from _bounded_input import read_input
from _skill_tokens import _WORD_RE, _stems, _word_variants, tokenize

CODEX = "--codex" in sys.argv[1:]
AGY = "--agy" in sys.argv[1:]
if (CODEX or AGY) and os.environ.get("LOOM_CODEX_FORWARD"):
    sys.exit(0)
MAX_SUGGESTIONS = 5
MIN_SCORE = 2
DEBUG = os.environ.get("LOOM_SKILL_DEBUG", "") == "1"
STOPWORDS = frozenset({
    "add", "build", "change", "check", "close", "copy", "create", "debug",
    "delete", "deploy", "find", "fix", "get", "help", "install", "list",
    "make", "move", "open", "pull", "push", "read", "remove", "run", "send",
    "set", "show", "start", "stop", "test", "update", "use", "write",
    "app", "bug", "class", "code", "config", "data", "error", "file",
    "function", "issue", "log", "method", "new", "old", "output", "plan",
    "project", "script", "setup", "tool", "type", "value", "claude", "loom",
    "stage", "job", "state", "result", "backend", "event", "hook", "option",
    "session", "token", "context", "sync", "agent", "model", "report",
    "graph", "document", "prompt", "review", "comment",
})
_AGENT_ID_RE = re.compile(r"^[A-Za-z0-9._-]+$")


def _is_machine_generated(prompt):
    """Mirror `is_machine_generated` (loom/src/commands/hook/user_prompt.rs):
    task-notification XML, or one of the fixed sentences printed when a
    background agent is stopped or a turn opens with a caveat. None of these
    are a human asking a question, so retrieving skills against them is pure
    noise."""
    text = prompt.lstrip()
    return (
        text.startswith("<")
        or text.startswith("Background agent ")
        or text.startswith("Caveat: ")
    )


def _sanitize_agent_id(raw):
    """Mirror `_loom_sanitize_agent_id` (_read_discipline.sh): an id outside
    `[A-Za-z0-9._-]`, or a missing one, becomes "main" so it can never escape
    the ledger directory it is used to name a file within."""
    if raw and _AGENT_ID_RE.match(raw):
        return raw
    return "main"


def _ledger_path(agent_id, fallback_sid):
    """Ask `_loom_ledger_file skills <agent_id> <fallback_sid>` (shared with
    the other read-discipline hooks, _read_discipline.sh:135-154) for this
    session's "skills" ledger path. `$0` is set to the library's own path so
    its internal `dirname "$0"` resolves the sibling _read_ledger.sh
    correctly. None when the library is not installed beside this hook, bash
    is unavailable, or the call fails - the ledger is advisory."""
    hook_dir = os.path.dirname(os.path.abspath(__file__))
    library = os.path.join(hook_dir, "_read_discipline.sh")
    if not os.path.isfile(library):
        return None
    try:
        result = subprocess.run(
            ["bash", "-c", 'source "$0" >/dev/null 2>&1; _loom_ledger_file "$1" "$2" "$3"',
             library, "skills", agent_id, fallback_sid or "unknown"],
            capture_output=True, text=True, timeout=2, check=True,
        )
    except (OSError, ValueError, subprocess.SubprocessError):
        return None
    path = result.stdout.strip()
    return path or None


def _ledger_seen(path):
    seen = set()
    try:
        with open(path) as fh:
            for line in fh:
                name = line.split("\t", 1)[0].strip()
                if name:
                    seen.add(name)
    except (OSError, ValueError):
        pass
    return seen


def _ledger_record(path, names):
    if not names:
        return
    try:
        directory = os.path.dirname(path)
        if directory:
            if os.path.islink(directory):
                return
            os.makedirs(directory, exist_ok=True)
        if os.path.islink(path):
            return
        stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")
        with open(path, "a") as fh:
            for name in names:
                fh.write(f"{name}\t{stamp}\n")
    except OSError:
        pass


def _agent_root():
    # The tree this copy is installed in: ~/.claude, ~/.codex and
    # ~/.gemini/config each hold one.
    hook_dir = os.path.dirname(os.path.abspath(__file__))
    if os.path.basename(hook_dir) == "loom" and os.path.basename(os.path.dirname(hook_dir)) == "hooks":
        return os.path.dirname(os.path.dirname(hook_dir))
    if CODEX:
        return os.environ.get("CODEX_HOME") or os.path.expanduser("~/.codex")
    if AGY:
        return os.path.expanduser("~/.gemini/config")
    return os.path.expanduser("~/.claude")


AGENT_ROOT = _agent_root()
INDEX_FILE = os.path.join(AGENT_ROOT, "hooks/loom/skill-keywords.json")
SKILLS_DIR = os.path.join(AGENT_ROOT, "skills")
# agy's catalog is beside its config directory, the others' inside their root.
CATALOG_ROOT = os.path.dirname(AGENT_ROOT) if AGY else AGENT_ROOT
CATALOG_DIR = os.path.join(CATALOG_ROOT, "loom-skill-catalog")
DEBUG_LOG = os.path.join(AGENT_ROOT, "hooks/loom/skill-trigger.log")


def _debug(msg):
    if DEBUG:
        try:
            with open(DEBUG_LOG, "a") as log:
                log.write(msg + "\n")
        except OSError:
            pass


def _is_name_match(keyword, skill_name):
    """A stopword keyword (e.g. "model") only counts as a name match on EXACT
    equality with the effective name - a mere prefix match would let a bare
    generic word solo-qualify a skill like loom-model-evaluation, which is
    the single-generic-word false positive the evidence rule exists to
    block. Non-stopword keywords keep the prefix-match behavior."""
    effective = skill_name[5:] if skill_name.startswith("loom-") else skill_name
    if keyword == effective:
        return True
    if keyword in STOPWORDS:
        return False
    return len(keyword) >= 4 and effective.startswith(keyword)


def _load_index():
    try:
        with open(INDEX_FILE) as source:
            index = json.load(source)
        return {key: names for key, names in index.items()
                if isinstance(key, str) and isinstance(names, list)
                and all(isinstance(name, str) for name in names)}
    except (OSError, ValueError, AttributeError):
        return {}


def _tokens(prompt, index):
    return tokenize(prompt, index, STOPWORDS)


def _keys_of(word, index):
    """What `_tokens(word, index) & index.keys()` yields for one prompt word,
    by direct lookups: `tokenize` scans the whole index on every call."""
    keys = set()
    for variant in _word_variants(word):
        if len(variant) <= 1:
            continue
        if variant in index:
            keys.add(variant)
        elif variant not in STOPWORDS and (stem := _stems(variant, index)):
            keys.add(stem)
    return keys


def _word_keys(prompt, index):
    """The index keys each distinct prompt word reaches on its own: the word
    and its pieces. Words with the fewest keys come first, so that "node" takes
    the `node` key and leaves "node:test" its own."""
    words = set(_WORD_RE.findall(prompt.lower()))
    found = [_keys_of(word, index) for word in words]
    return sorted(found, key=lambda keys: (len(keys), sorted(keys)))


def _score_word(keys, index, scores, matched):
    """One prompt word gives each skill at most one hit, on a key no earlier
    word took. A key matching the skill's name is preferred."""
    reached = {}
    for key in keys:
        for skill in index[key]:
            reached.setdefault(skill, []).append(key)
    for skill, candidates in reached.items():
        fresh = [key for key in candidates if key not in matched.get(skill, [])]
        if fresh:
            best = min(fresh, key=lambda key: (not _is_name_match(key, skill), key))
            scores[skill] = scores.get(skill, 0) + 1
            matched.setdefault(skill, []).append(best)


def _score_keywords(prompt, index):
    """A phrase hit scores 2 and a single word 1."""
    scores, matched = {}, {}
    for token in _tokens(prompt, index):
        if " " in token:
            for skill in index.get(token, []):
                scores[skill] = scores.get(skill, 0) + 2
                matched.setdefault(skill, []).append(token)
    for keys in _word_keys(prompt, index):
        _score_word(keys, index, scores, matched)
    return scores, matched


def _project_types(cwd, prompt):
    try:
        result = subprocess.run(
            [os.environ.get("LOOM_BIN") or "loom", "hook", "project-types"],
            input=json.dumps({"cwd": cwd, "prompt": prompt}),
            capture_output=True, text=True, timeout=3, check=True,
        )
        profile = json.loads(result.stdout)
        types = profile.get("types", [])
        if isinstance(types, list):
            return profile, [item for item in types if isinstance(item, dict)
                             and isinstance(item.get("kind"), str)
                             and isinstance(item.get("path"), str)]
    except (OSError, ValueError, AttributeError, subprocess.SubprocessError) as error:
        _debug(f"Project discovery unavailable: {error}")
    return {}, []


def _skill_roots(cwd, root):
    roots = []
    if CODEX:
        current = os.path.realpath(cwd)
        boundary = os.path.realpath(root or cwd)
        while current == boundary or current.startswith(boundary + os.sep):
            roots.append(os.path.join(current, ".agents/skills"))
            if current == boundary:
                break
            current = os.path.dirname(current)
        roots.append(os.path.expanduser("~/.agents/skills"))
    roots.extend((SKILLS_DIR, CATALOG_DIR))
    return roots


def _locate_skill_md(skill_name, roots):
    if not re.fullmatch(r"[a-zA-Z0-9_-]+", skill_name):
        return None
    for root in roots:
        path = os.path.join(root, skill_name, "SKILL.md")
        if os.path.isfile(path):
            return path
    return None


def _add_project_matches(types, roots, scores, matched):
    for item in types:
        kind = item["kind"]
        # Detection identifies a skill directly. "react" also indexes TypeScript;
        # expanding detected types through that index caused asymmetric scoring.
        # A detected type adds one tie-breaking point and a marker; neither
        # qualifies a skill without a prompt keyword hit of its own.
        for skill in ("loom-" + kind, kind):
            if _locate_skill_md(skill, roots):
                scores[skill] = scores.get(skill, 0) + 1
                path = json.dumps(item["path"] or ".")[1:-1]
                marker = f"repo:{kind} ({path})"
                if marker not in matched.setdefault(skill, []):
                    matched[skill].append(marker)
                break


def _name_hit_with_own_marker(name, matched):
    """True when the skill has its own repo marker and a prompt keyword that
    matches its name (see `_is_name_match`)."""
    hits = matched.get(name, [])
    return any(hit.startswith("repo:") for hit in hits) and any(
        not hit.startswith("repo:") and _is_name_match(hit, name) for hit in hits
    )


def _rank(scores, matched, keyword_scores):
    """Qualify on prompt evidence: `keyword_scores` (`scores` captured before
    `_add_project_matches`) reaching MIN_SCORE, i.e. a phrase hit or two
    distinct single words; or a name hit beside the skill's own repo marker.
    A marker never qualifies a skill by itself; its point only orders."""
    qualified = {
        name: score for name, score in scores.items()
        if keyword_scores.get(name, 0) >= MIN_SCORE
        or _name_hit_with_own_marker(name, matched)
    }
    if len(qualified) > 1:
        qualified.pop("loom-skills", None)
    return sorted(qualified.items(), key=lambda item: (
        -item[1], -len(matched[item[0]]), item[0],
    ))[:MAX_SUGGESTIONS]


def _render_one(skill, matched, roots):
    path = _locate_skill_md(skill, roots)
    if not path:
        return None
    keywords = ", ".join(sorted(matched[skill])[:4])
    return f"  - {skill} (matched: {keywords}) -- {json.dumps(path)}"


def _render(top, matched, roots):
    lines = [_render_one(skill, matched, roots) for skill, _score in top]
    lines = [line for line in lines if line]
    if not lines:
        return None
    return ("SKILL MATCH: skills matching this request (keyword hits shown; "
            "repo: markers are context, not a reason to load).\n"
            + "\n".join(lines))


def main():
    if sys.stdin.isatty():
        return
    try:
        data = json.loads(read_input())
    except (OSError, ValueError):
        return
    if not isinstance(data, dict) or not isinstance(data.get("prompt"), str) or not data["prompt"]:
        return
    prompt = data["prompt"]
    if _is_machine_generated(prompt):
        return
    cwd = data.get("cwd") or os.getcwd()
    if not isinstance(cwd, str):
        return
    index = _load_index()
    scores, matched = _score_keywords(prompt, index)
    if not scores:
        return
    profile, types = _project_types(cwd, prompt)
    roots = _skill_roots(cwd, profile.get("root"))
    scores = {name: score for name, score in scores.items() if _locate_skill_md(name, roots)}
    keyword_scores = dict(scores)
    _add_project_matches(types, roots, scores, matched)
    top = _rank(scores, matched, keyword_scores)
    if not top:
        return
    raw_agent_id = data.get("agent_id")
    agent_id = _sanitize_agent_id(raw_agent_id if isinstance(raw_agent_id, str) else None)
    session_id = data.get("session_id")
    ledger = _ledger_path(agent_id, session_id if isinstance(session_id, str) else None)
    if ledger:
        seen = _ledger_seen(ledger)
        top = [item for item in top if item[0] not in seen]
    context = _render(top, matched, roots)
    if context:
        if ledger:
            _ledger_record(ledger, [name for name, _score in top])
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "UserPromptSubmit", "additionalContext": context,
        }}))


if __name__ == "__main__":
    main()
