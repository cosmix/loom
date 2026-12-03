# hosted-core / identity — who a request is (security-sensitive)

Read `../common.md` first. Section 01 "Reaching a hosted planner", "Sign-in providers", "Hosting
without a sign-in provider", "Identity" and "Requests without an identity" are your contract.
This code decides who may act as whom: write it so every decision is a pure function of the
request head, the peer address, the configuration and the clock, and test each refusal.

## You own

`loom/src/plan_server/hosted/identity/` — `mod.rs` (`IdentityGate`, `Identified`,
`IdentityDenied`), `person.rs`, `assertion.rs`, `keys.rs` (`KeyCache`), `headers.rs`,
`forwarded.rs`, `open.rs`, `lease.rs` (`IdentityLeases`), and `tests.rs`.
The signatures in `../common.md` are pinned; the gate worker calls them in parallel with you.
`IdentityGate::new` takes `Option<KeyCache>`: `Some` for an assertion provider, `None` for headers
mode and the open planner.

## Order of checks in `IdentityGate::admit`

1. **Peer trust.** Normalise the peer first: an IPv4-mapped IPv6 address becomes its IPv4 form
   (`IpAddr::to_canonical`), since a dual-stack listener reports `::ffff:a.b.c.d`. Then
   `trusted = config.trusted_proxies.is_empty() || any(net.contains(peer))`. With a non-empty list
   and an untrusted peer, forwarded headers and identity headers are ignored as if absent (a
   direct request around the proxy then has no identity and is refused).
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
     that contains the public origin's host name without any port, whatever port the origin
     uses. For `pomerium` also require `iss` equal to that same host name (Pomerium's "Getting
     the user's identity" guide requires `iss` and `aud` to match the route's domain); a missing
     or different `iss` is `NotSignedIn { reason: "wrong_issuer" }`, checked separately from the
     audience and the signature. Take the person's fields from the configured claim names; `groups` may be an array of
     strings or one comma-separated string.
   - Headers mode: read the configured header names. An empty or missing id header is
     `NotSignedIn`. Any configured identity header (id, name, email, avatar, groups) that occurs
     more than once in the request, matched without regard to case, is
     `NotSignedIn { reason: "duplicate_header" }` (plan Decision 30), with a unit test per field.
     Groups header: comma-separated.
   - The id is trimmed and must be 1 to 256 characters with no control characters; the display
     name, email and avatar are trimmed, at most 256 characters, control characters removed; an
     avatar that is not an `https://` URL is dropped (the hosted page's CSP allows images from
     `https:` only). `display_name` falls back to email, then id.

`NotSignedIn.reason` is a fixed word for the operator log (`missing`, `expired`, `bad_signature`,
`wrong_audience`, `wrong_issuer`, `untrusted_peer`, `unknown_key`, `duplicate_header`), never the token text.

## `jsonwebtoken`: read the crate before coding

Not checked at plan time (the crate registry was unreachable): whether `jsonwebtoken`'s `Validation.algorithms` may mix key families, the name of its aws-lc
feature, and EdDSA keys taken from a JWK. Read the installed crate source (its
`manifest_path` in `cargo metadata --manifest-path loom/Cargo.toml`, after the stage foundation's
`cargo add`) before coding. Build one
`Validation` per key family (EC for `ES256`, RSA for `RS256`, OKP for `EdDSA`), chosen by the
key the `kid` names, and write one admitting unit test per family (ES256, RS256, EdDSA) with
test-only key fixtures committed in `tests.rs`. Report the feature names you used.

## Keys (`keys.rs`)

`KeySource::Url` is fetched with the `reqwest` blocking client (10 s timeout) as a JWKS
(`jsonwebtoken::jwk::JwkSet`); `KeySource::File` is read as a JWKS JSON file or, when it does not
parse as one, a single PEM public key with no `kid`. `KeyCache` is `Clone` (an `Arc` inside). On a
token whose `kid` is unknown, refetch the URL at most once per 60 s (a `Mutex<Instant>`), off the
request path's lock: the request waits for at most one fetch and never holds a lock across it.
Either source (URL or file) is also reloaded when the cached set is older than 10 minutes: the first
verification after that starts one refetch and verifies against the cached set meanwhile, so a
key the provider retired stops admitting within about 10 minutes even though its `kid` is
known. A failed refetch keeps the cached set and logs one `OpEvent::Warning`.
`KeyCache::load` fails when the source cannot be read or holds no usable key; the up-front check
calls it, so an unreachable key source stops the planner.

## Sign-out URL

`plan.sign_out_url` when set; else per kind on the public origin: oauth2-proxy
`/oauth2/sign_out`, pomerium `/.pomerium/sign_out`, traefik-forward-auth `/_oauth/logout`;
entra-app-proxy the absolute `https://login.microsoftonline.com/common/oauth2/v2.0/logout`,
whatever host the request reached (the application proxy has no sign-out address on the
planner's host; section 01 "Requests without an identity"); Authelia has none (the check refuses
to start without one); an open planner has none.

`entra-app-proxy` reads identity headers like the other header kinds, with the field names of
the config brief's table, and trusts them only from `--trusted-proxy` addresses when the list is
set (the connector's address). Microsoft's documentation does not say whether the Entra connector
replaces a client-supplied header of the same name (plan Decision 30); the trusted-proxy list keeps
a request that bypasses the connector from naming a person, and the duplicate-header rule in
headers mode refuses a request where the connector's header and a client's copy both arrive.

## Open planner (`open.rs`)

`pub fn mint_cookie(port: u16) -> io::Result<(String, String)>` returns the id and the
`Set-Cookie` value (`Path=/; HttpOnly; SameSite=Lax`, a year's `Max-Age`; Lax so a link pasted
from another tool opens with the cookie). The person id is `nick:<id>`. The nickname is stored on
the person's `people` row (records worker's `upsert_person`).
`pub fn nickname_person(id: &PersonId, nickname: &str) -> Result<Person, &'static str>` validates
a nickname as 1 to 32 characters after trimming, with no control characters (the solo limit,
`presence.rs` `MAX_NAME_CHARS`), and returns the person with that `display_name`, or a short
reason the web worker's `POST /api/nickname` sends back in its 400 body.

## Identity leases (`lease.rs`)

`IdentityLeases` records, per `(PersonId, BrowserId)`, the instant of the last request the
provider vouched for: at most one entry per pair.
`touch(&self, id: &PersonId, browser: &BrowserId, now: Instant)` sets it;
`expired(&self, now: Instant) -> Vec<(PersonId, BrowserId)>` returns every pair whose last touch
is older than 5 minutes and drops those entries. Expiry is per pair: a session that ended in one
browser closes that browser's connections while the person's other browsers keep theirs. The gate
worker calls `touch` only when a provider is configured and never for a one-shot minted browser
id, and calls `expired` from the 1 s tick through `hosted::push::close_stale`.

## Contracts this worker's code must pass

`assertion-rejects-foreign-audience` (a token for another audience is refused with
`NotSignedIn`, and the same key's token with `iss` and `aud` `planner.example.com` and `Host`
`planner.example.com` admits `Person` with id `sub`), `assertion-rejects-foreign-issuer`, `assertion-rejects-hmac-algorithm`,
`headers-ignored-from-untrusted-peer`, `origin-must-match-public-origin` (sent with `Host`
`planner.example.com` from peer 127.0.0.1, inside trusted proxies `127.0.0.1/32`) (see the plan).
Unit tests beside your code cover expiry, a missing id, a bad signature, an unknown `kid` refetch
limited to one per minute (inject the clock), a retired key refused after the 10-minute refresh
(inject the clock; rewrite the `file:` source without the key between loads), a missing
and a foreign `iss` each refused with `wrong_issuer` while audience and signature are valid, forwarded headers from an untrusted peer, an
IPv4-mapped trusted peer, an `aud` on a non-default port, an `http://` avatar dropped, lease
expiry per pair, a refused nickname, and the field sanitising rules. Generate test keys in the
tests (`jsonwebtoken` encodes; build key pairs from fixed PKCS#8 PEMs committed in the test file)
and serve a JWKS from a `TempDir` file; no test touches the network.

## Report

Each refusal reason word, the crate features actually used, how algorithms map to key families,
and anything in the provider field names you had to change.
