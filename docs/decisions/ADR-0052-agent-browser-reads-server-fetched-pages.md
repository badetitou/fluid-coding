# ADR-0052 — Agent browser: the server fetches pages, the panel shows what the agent reads

- Status: proposed
- Date: 2026-11-30
- Deciders: Benoit (to validate)
- Relates to: #129 (embedded browser panel), ADR-0031 (MCP tool server, proposed), ADR-0037 (tool
  catalogue from the running server), ADR-0020 (native shell external links)

## Context

Fluid-Agent should show the page an agent is reading and let agents open a URL and read its text.
Three engines were considered for the first slice:

- **Native child webview in the macOS shell (WKWebView).** Shows real pages with JavaScript, but the
  shell hosts one `WKWebView` today (`crates/fluid-cli/src/window.rs`). A second, positioned webview
  needs new AppKit layout code, cannot be tested by `cargo test`, and cannot give the agent text
  without a script bridge. Screenshots and interaction, which are out of scope here, would need it.
- **An `<iframe>` of the live URL in the web UI.** Most sites refuse framing (`X-Frame-Options`,
  `frame-ancestors`), and a cross-origin frame cannot be read, so `read_page_text` could not work.
- **The server fetches the page and extracts its visible text.** `fluid-server` already depends on
  `reqwest` and runs in the same process as the agent bridge, so the text an agent reads is the same
  bytes the panel shows. It is deterministic and testable with `cargo test`, with no GUI.

ADR-0031 keeps all agent-visible state behind `fluid-server` loopback routes, so the browser state
belongs there too. Pages are untrusted input, and a URL an agent may open can point at the user's own
network, so the fetch boundary needs explicit rules.

## Decision

1. **Engine for this slice: server-fetched pages.** `fluid-server` fetches an `http` or `https` URL with
   `reqwest`, extracts the visible text, and keeps one current page in memory. The web panel renders the
   stored title, URL and extracted text. It does not embed the live site. A native webview is a later
   ADR, for JavaScript pages, screenshots and interaction.

2. **Pure rules in `fluid-core` (`browser.rs`).** URL validation, host blocking and visible-text
   extraction from HTML are pure functions with no I/O, so they compile to `wasm32` and are unit-tested.
   Accepted URLs use only `http` or `https`, have a host, and carry no user information. Blocked hosts
   are `localhost`, `*.localhost`, single-label names (no dot, which search domains can resolve to the
   local network), and IP literals that are loopback, private, link-local, unspecified or multicast.
   HTML text extraction (`html_text.rs`) drops `script`, `style`, `noscript`, `template`, `title` and
   comments, turns block tags into spaces and decodes common entities. `text/plain` bodies are kept as
   words, without markup parsing. Text is capped at 200 000 characters and flagged when cut.

3. **Fetch limits in `fluid-server` (`browser.rs`).** 15 s total timeout, at most 5 redirects (each target
   re-checked against the host rules), at most 2 MiB of body, and only `text/html` or `text/plain`
   responses. Any other content type is a typed error, not an empty page.

4. **Typed errors, no silent failure.** `fluid_core::BrowserError` names each refusal: `InvalidUrl`,
   `UnsupportedScheme`, `BlockedHost`, `NoPageOpen`. The fetch adds `LoadFailed`, `Timeout`,
   `HttpStatus(u16)`, `UnsupportedContent`, `TooLarge` and `RedirectRefused`. Invalid input maps to 422,
   load failures to 502, and no page loaded to 409. A failed load leaves the previous page in place and
   returns the error; the panel shows the error and the URL the user typed.

5. **Routes (served, so they enter `TOOL_CATALOG`, ADR-0037).**
   - `GET /api/browser/page` returns the current page or `null`.
   - `POST /api/browser/open` takes `{ "url": string }` and returns the loaded page.
   - `GET /api/browser/text` returns the current page's visible text (the `read_page_text` tool).
   The tool names are `open_url` (`POST /api/browser/open`) and `read_page_text` (`GET /api/browser/text`).
   `open_url` does not change files, so it gets a new access level, `browse`, not `write`. The
   `write` set stays exactly `upsert_tag` and `propose_patch`.

6. **Agents reach these tools only through the MCP bridge (ADR-0031).** No private tool loop is added
   (AGENTS.md rule 5). Until the bridge exists, the catalogue and routes are available to the web UI and
   to a local client, but no agent CLI can call them. This is stated as an open gap in the task, not
   hidden.

## Consequences

Positive:

- The agent and the user read the same extracted text, and the whole path is testable without a GUI.
- No new process, no webview, no new native surface; `reqwest` and `scraper`-free extraction keep the
  dependency footprint small.
- Blocked hosts stop the agent from reading the user's loopback and LAN services through the browser.

Negative:

- Pages that need JavaScript render little or no text. The panel shows the extracted text, not a
  screenshot, so the user can see that a page came back nearly empty.
- No cookies, login, or profile data. This is intentional: out of scope for this slice.
- Blocked-host checks apply to the URL text and to IP literals. A public DNS name that resolves to a
  private address is not caught by this slice. Closing that needs a resolver hook and is a follow-up.
- A later native webview would be a second page engine. This ADR's text extraction would then serve
  only agents, so the choice is revisited when interaction lands.

## Alternatives considered

- **Native WKWebView child view.** Deferred: needs AppKit layout, a script bridge for text and no test
  seam. Revisit with interaction and screenshots.
- **`<iframe src=live-url>`.** Rejected: frames are blocked by many sites and cannot be read.
- **Headless browser binary (Chromium).** Rejected for now: a large external dependency the user must
  install, and an uncontrolled process for an agent to drive.
- **Allow loopback and LAN hosts for dev servers.** Rejected for v1: it lets a fetched page or an agent
  reach fluid's own loopback API. A later opt-in setting can add specific hosts.
