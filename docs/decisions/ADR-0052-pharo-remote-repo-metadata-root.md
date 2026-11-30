# ADR-0052 — Pharo projects declare a remote repo and a metadata-only root

- Status: accepted
- Date: 2026-11-30
- Deciders: Benoit

## Context

`ProjectManifest` and `Repo` model a local checkout: every repository has a `path` relative to a
workspace root, and most adapters resolve files by joining that path. Pharo work is different. The
image lives in a running Pharo toolchain, not in a Tonel checkout inside fluid-coding's workspace;
code is reached through PLexus/MCP. What fluid-coding must keep locally is the project definition,
task state, sessions and caches — metadata, under the fluid home, not a second copy of the source.

`Repo.remote_url` already exists and `fluid_index::origin_url` falls back to it when git is
unavailable. That is enough to resolve the GitHub/GitLab repository and its issues without cloning.
The language contracts already describe a `pharo-live` provider and a PLexus command, but the project
model has no project type and no way to express a repo without a local path.

Existing `.fluid-coding/project.json` files have no `kind` field, and local projects must keep their
current path-based behaviour.

## Decision

1. Add a `ProjectKind` to the pure core: `local` is the serde default, so manifests written before
   this ADR stay local. `pharo` is the second value.
2. A `pharo` project's local root is **metadata only**: it lives under the fluid home (for example
   `~/.fluid-coding/projects/<id>`). It is not a checkout, and no Tonel source is indexed from it.
   The core stores the path as data; only upper layers expand or create it.
3. A `pharo` project declares its code repository by a validated `remoteUrl`, not by a local `path`.
   `Repo.path` becomes optional; local projects still require it. `origin_url` first asks git when a
   local directory exists, then uses `remoteUrl`, so forge resolution keeps working with no git
   directory at all.
4. PLexus is the single declared code-access path for `pharo` projects. The core carries a pure
   `ProjectPharoConfig` (`mode: plexus`, default command and project) and a `pharo-live`
   `ProviderMode::Live` manifest with `images`, `tests`, `eval` and `writes` capabilities. No I/O,
   process, network or image implementation lives in `fluid-core`; those belong to a later MCP
   adapter behind the existing typed plugin ports.
5. zod contracts, the shared fixture and both Rust and Vitest round-trip tests move with the Rust
   structs. A missing `kind` still parses as `local`, and a pharo repo without `path` still parses.

## Consequences

- Local projects are unchanged: they keep their required relative repo path and their git-based
  origin resolution. Only the wire type of `path` becomes optional.
- The forge can be resolved from a declared remote URL even when the metadata root has no `.git`.
- A pharo project can be created and discussed before any source is downloaded or indexed; live code
  queries require the PLexus adapter, which is out of scope here.
- Static Tonel providers remain available for existing local projects; they are not the code path of
  a `pharo` project.
- Future setup and adapter work builds on these contracts instead of inventing a second project type
  or a direct HTTP route into an image.

## Out of scope

- Downloading, cloning or indexing Pharo source, creating images, and running PLexus/MCP.
- Implementing the setup form that creates a pharo project from a GitHub URL.
- Changing indexing, edits, checkpoints or task behaviour for `local` projects.
