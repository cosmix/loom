# hosted-core / identity — who a request is (security-sensitive)

Read `../common.md` first. Section 01 "Reaching a hosted planner", "Sign-in providers", "Hosting
without a sign-in provider", "Identity" and "Requests without an identity" are your contract.
This code decides who may act as whom: write it so every decision is a pure function of the
request head, the peer address, the configuration and the clock, and test each refusal.

## You own

`loom/src/plan_server/hosted/identity/` — `mod.rs` (`IdentityGate`, `Identified`,
`IdentityDenied`), `person.rs`, `assertion.rs`, `keys.rs` (`KeyCache`), `headers.rs`,
`forwarded.rs`, `open.rs`, `lease.rs` (`IdentityLeases`), and their `*_tests.rs` files.
The signatures in `../common.md` are pinned; the gate worker calls them in parallel with you.

## Order of checks in `IdentityGate::admit`

1. **Peer trust.** `trusted = config.trusted_proxies.is_empty() || any(net.contains(peer.ip()))`.
   With a non-empty list and an untrusted peer, forwarded headers and identity headers are
   ignored as if absent (a direct request around the proxy then has no identity and is refused).
2. **Public origin.** Pinned public URL when set; else `X-Forwarded-Proto` and `X-Forwarded-Host`
   from a trusted peer (first value of a comma list, scheme `http` or `https` only, host validated
   as an authority: no userinfo, no path, no control characters), else `http://<Host>`.
3. **Host.** With a pinned public URL, the `Host` header (or `X-Forwarded-Host` from a trusted
   peer) must equal its authority, compared case-insensitively with the default port normalised;
   else `ForbiddenHost`. Without one, any host is accepted (section 01).
4. **Origin.** On every POST and every WebSocket upgrade, `Origin` must equal the public origin
   exactly; else `ForbiddenOrigin`. A GET may omit it.
5. **Identity.**
   - No provider (open planner): `OpenVisitor { cookie }` with the value of
     `loom_plan_person_<port>` when it is 32 lowercase hex characters, else `None`.
   - Assertion mode: read `assertion_header`; verify with `jsonwebtoken` (crate added by the
     stage foundation) against `KeyCache` by `kid`; algorithms allowed: `ES256`, `RS256`,
     `EdDSA` only (never `none`, never an HMAC algorithm, whatever the token's header says);
     require `exp` (60 s leeway), check `nbf` when present, and require an `aud` (string or array)
     that contains the public origin's host (host only, no port when it is the default). Take the
     person's fields from the configured claim names; `groups` may be an array of strings or one
     comma-separated string.
   - Headers mode: read the configured header names. An empty or missing id header is
     `NotSignedIn`. Groups header: comma-separated.
   - The id is trimmed and must be 1 to 256 characters with no control characters; the display
     name, email and avatar are trimmed, at most 256 characters, control characters removed; an
     avatar that is not an `http://` or `https://` URL is dropped. `display_name` falls back to
     email, then id.

`NotSignedIn.reason` is a fixed word for the operator log (`missing`, `expired`, `bad_signature`,
`wrong_audience`, `untrusted_peer`, `unknown_key`), never the token text.

## Keys (`keys.rs`)

`KeySource::Url` is fetched with the `reqwest` blocking client (10 s timeout) as a JWKS
(`jsonwebtoken::jwk::JwkSet`); `KeySource::File` is read as a JWKS JSON file or, when it does not
parse as one, a single PEM public key with no `kid`. `KeyCache` is `Clone` (an `Arc` inside). On a
token whose `kid` is unknown, refetch the URL at most once per 60 s (a `Mutex<Instant>`), off the
request path's lock: the request waits for at most one fetch and never holds a lock across it.
`KeyCache::load` fails when the source cannot be read or holds no usable key; the up-front check
calls it, so an unreachable key source stops the planner.

## Sign-out URL

`plan.sign_out_url` when set; else per kind on the public origin: oauth2-proxy
`/oauth2/sign_out`, pomerium `/.pomerium/sign_out`, traefik-forward-auth `/_oauth/logout`;
Authelia has none (the check refuses to start without one); an open planner has none.

## Open planner (`open.rs`)

`pub fn mint_cookie(port: u16) -> io::Result<(String, String)>` returns the id and the
`Set-Cookie` value (`Path=/; HttpOnly; SameSite=Lax`, a year's `Max-Age`; Lax so a link pasted
from another tool opens with the cookie). The person id is `nick:<id>`. The nickname is stored on
the person's `people` row (records worker's `upsert_person`); `pub fn nickname_person(id, nickname)
-> Person` validates a nickname as 1 to 32 characters after trimming, no control characters (the
solo limit, `presence.rs` `MAX_NAME_CHARS`).

## Identity leases (`lease.rs`)

`IdentityLeases` records, per `(PersonId, browser cookie value)`, the instant of the last request
the provider vouched for. `pub fn touch(&self, id, browser, now)`, `pub fn expired(&self, now) ->
Vec<PersonId>` (lease older than 5 minutes and no fresher lease for that person). The gate worker
calls `expired` from the 1 s tick and closes those people's connections. Keep at most one entry per
pair; drop entries when the last connection of a person closes.

## Contracts this worker's code must pass

`assertion-rejects-foreign-audience`, `assertion-rejects-hmac-algorithm`,
`headers-ignored-from-untrusted-peer`, `origin-must-match-public-origin` (see the plan). Unit tests
beside your code cover expiry, a missing id, a bad signature, an unknown `kid` refetch limited to
one per minute (inject the clock), forwarded headers from an untrusted peer, and the field
sanitising rules. Generate test keys in the tests (`jsonwebtoken` encodes; build an ES256 key pair
from a fixed PKCS#8 PEM committed in the test file) and serve a JWKS from a `TempDir` file; no
test touches the network.

## Report

Each refusal reason word, the crate features actually used, and anything in the provider field
names you had to change.
