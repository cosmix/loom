import { CopyIcon, LockIcon } from "lucide-react";
import { useAtomValue } from "jotai";
import { useId, useRef, type ReactElement } from "react";

import type { FetchMode, FetchPolicy } from "@/plan/api/schema-web-fetch";
import { isHolderAtom, serverInfoAtom } from "@/plan/state/atoms";
import { CopyButton, selectContents } from "@/plan/markdown/copy-button";
import { ActionError } from "@/plan/ui/action-error";
import { BusyText } from "@/plan/ui/busy-text";
import { DisabledReason } from "@/plan/ui/disabled-reason";
import { AllowlistPanel } from "./allowlist-panel";
import { PaneBlock, SettingsPane } from "./settings-pane";
import { usePolicy, type Save } from "./web-fetch-policy";
import "./web-fetch.css";

/** Each mode with the trade-off it makes; the server applies it from each session's next fetch. */
const MODES: readonly { mode: FetchMode; title: string; sub: string }[] = [
  { mode: "ask", title: "Ask every time", sub: "A decision card for every fetch" },
  {
    mode: "listed",
    title: "Allow listed domains",
    sub: "A listed host and its subdomains go through without asking; any other host asks",
  },
  {
    mode: "only",
    title: "Only listed domains",
    sub: "Claude may fetch the listed domains and nothing else",
  },
  {
    mode: "always",
    title: "Always allow",
    sub: "Every fetch goes through without asking; the chat lists each one",
  },
  { mode: "never", title: "Never", sub: "Every fetch is refused, even one a chat allowed" },
];
/** The modes that read the host list; in the others the list has no effect. */
const USES_HOSTS: readonly FetchMode[] = ["listed", "only"];
/** What a hosted planner's operator runs; the settings are not changeable from the browser. */
const OPERATOR_COMMANDS = [
  "loom config --key plan.web_fetch_mode <ask|listed|only|always|never>",
  'loom config --key plan.web_fetch_hosts "example.com,docs.example.org"',
] as const;
const NOT_HOLDER = "Only the browser holding authoring changes these";

type PolicyProps = { policy: FetchPolicy; editable: boolean; saving: boolean; save: Save };

/** The modes as one edged list; the chosen row is filled. */
function ModeChoice({ policy, editable, saving, save }: PolicyProps): ReactElement {
  const name = useId();
  return (
    <div role="radiogroup" aria-label="When a session fetches a web page" className="ps-modes">
      {MODES.map(({ mode, title, sub }) => (
        <label key={mode} className="ps-mode">
          <input
            type="radio"
            name={name}
            value={mode}
            checked={policy.mode === mode}
            disabled={!editable || saving}
            aria-labelledby={`${name}-${mode}`}
            aria-describedby={`${name}-${mode}-sub`}
            onChange={() => void save({ ...policy, mode })}
            className="ps-fetch-radio"
          />
          <span className="ps-row-text">
            <span id={`${name}-${mode}`} className="ps-row-title">
              {title}
            </span>
            <span id={`${name}-${mode}-sub`} className="ps-row-sub">
              {sub}
            </span>
          </span>
        </label>
      ))}
    </div>
  );
}

function CommandRow({ command }: { command: string }): ReactElement {
  const code = useRef<HTMLElement>(null);
  return (
    <li className="ps-command">
      <code ref={code}>{command}</code>
      <CopyButton
        text={command}
        label={`Copy ${command}`}
        icon={CopyIcon}
        onFailed={() => selectContents(code.current)}
      />
    </li>
  );
}

/** The two commands that change a hosted planner's policy, each with a copy button. */
function OperatorCommands(): ReactElement {
  return (
    <div className="ps-block">
      <p className="ps-block-title">To change this, the operator runs</p>
      <ul className="mt-2 grid gap-2">
        {OPERATOR_COMMANDS.map((command) => (
          <CommandRow key={command} command={command} />
        ))}
      </ul>
    </div>
  );
}

function HostedPolicy(props: Omit<PolicyProps, "editable">): ReactElement {
  const { title, sub } = MODES.find(({ mode }) => mode === props.policy.mode)!;
  return (
    <PaneBlock title="Chosen by whoever runs this planner">
      <dl className="ps-row-text">
        <dt className="ps-hint">When a session fetches a web page</dt>
        <dd className="ps-row-title">{title}</dd>
        <dd className="ps-row-sub">{sub}</dd>
      </dl>
      {USES_HOSTS.includes(props.policy.mode) && (
        <div className="ps-block">
          <AllowlistPanel {...props} editable={false} />
        </div>
      )}
      <OperatorCommands />
    </PaneBlock>
  );
}

function SoloPolicy(props: PolicyProps): ReactElement {
  return (
    <>
      <PaneBlock title="When a session fetches a web page">
        <ModeChoice {...props} />
      </PaneBlock>
      {USES_HOSTS.includes(props.policy.mode) && (
        <div className="ps-block">
          <AllowlistPanel {...props} />
        </div>
      )}
    </>
  );
}

/** Every browser reads the fetch policy. Only the solo authoring holder can change it. */
export function WebFetchPane(): ReactElement {
  const hosted = useAtomValue(serverInfoAtom)?.hosted != null;
  const isHolder = useAtomValue(isHolderAtom);
  const { load, error, saving, save, retry } = usePolicy();
  return (
    <SettingsPane
      title="Web fetches"
      scope="configuration"
      saving={!hosted && saving}
      lede="An allowed fetch can carry what the session read to the site it names. Every fetch shows in the chat, asked or not."
    >
      {!hosted && !isHolder && (
        <p className="ps-row-reason" data-kind="info">
          <LockIcon aria-hidden="true" />
          <span>{NOT_HOLDER}</span>
        </p>
      )}
      {load.status === "ready" ? (
        hosted ? (
          <HostedPolicy policy={load.policy} saving={saving} save={save} />
        ) : (
          <SoloPolicy policy={load.policy} editable={isHolder} saving={saving} save={save} />
        )
      ) : load.status === "loading" ? (
        <p className="ps-hint ps-block">
          <BusyText>Loading web fetch settings</BusyText>
        </p>
      ) : (
        <div className="ps-block space-y-2 text-[13px]">
          <ActionError message={load.message} />
          <DisabledReason reason={null} label="Retry web fetch settings" onClick={retry}>
            Retry
          </DisabledReason>
        </div>
      )}
      {!hosted && error && (
        <div className="ps-block">
          <ActionError message={error} />
        </div>
      )}
    </SettingsPane>
  );
}
