# ADR-0070 — Tag manager: project-level tags in `.fluid/`, resolved in Rust

- Status: proposed
- Date: 2026-12-10
- Deciders: Benoit (to validate)
- Builds on: ADR-0063 (which removed the old tags of ADR-0004), ADR-0064 (kernel ports). Mockups:
  `docs/design/tag-definition-mockup.html` and `docs/design/architectural-map-mockup.html` (badge look).

## Context

ADR-0063 removed tags because they hung on fluid's own code graph. Tags are wanted again, as a project
service: a way to say "this crate is the Domain layer" or "these functions deserve a close review" once, and
have every plugin (the architectural map, an inspector, a review view) read it. The Model identifies
entities by key and holds the parent chain, files, kinds and relations, so tags can be a layer over it, not
a graph of their own (AGENTS rule 2).

## Decision

1. **Tags are a project service, not a port and not a plugin.** The definitions are one plain file,
   `.fluid/tags.json` (repository truth, written atomically). It is committed with the project. No cache,
   no database.
2. **Vocabulary.** A *concept* is a dimension (Layer, Crate, Ownership) with a name, a description, a scope
   (entity kinds `crate`, `module`, `type`, `function`) and a mode (`exclusive`: one tag per entity;
   `multi`). A *tag* belongs to one concept (name, colour, a pattern cue so colour is never the only
   signal, description). An entity is identified by its Model entity key. The wire names are `TagConcept`,
   `Tag` and `TagRef { tagId, conceptId, origin }`, with `origin` one of `own`, `inherited`, `rule`,
   `provided`.
3. **Sources and precedence.** Per entity and concept: a manual assignment (`own`) beats the user's rules
   (concept tag order, then rule order, `rule`), which beat plugin-provided tags (`provided`). A tag on a
   container is inherited by its members through the Model parent chain (`inherited`); a tag the member
   owns overrides the inherited one in an exclusive concept (in a multi concept they add up). An exclusion
   (`tagId`, `entity`) is per tag: the entity does not carry the tag and, since members inherit from it,
   neither do they. In an exclusive concept several matches are a *conflict*: the first by precedence wins
   and the preview lists the others.
4. **Rules**: by crate (a glob over Cargo workspace members; an entity's crate is the longest member
   directory that prefixes its file path, and for a namespace or module without a file it is derived from
   its descendants' files, then from its key), by path glob, by name regex, by entity kind, by relation
   (`dependsOn` or `calledBy` a crate or entity). A concept may also *generate one tag per crate*; generated
   tags are computed, never stored, and read-only. An invalid glob or regex is a typed `TagError`
   (`invalid_glob`, `invalid_regex`, ...); saving is refused with the full list of errors.
5. **Plugin-provided tags.** An Analysis plugin that wants to provide tags returns the result `tags.provide`
   (`{ provided: [{ concept, tag, entities: [key] }] }`, plus optional display fields). Ids are namespaced
   by the plugin id (`<plugin>:<concept>` and `<plugin>:<concept>/<tag>`); provided tags are read-only.
   Each provider can be enabled or disabled (`.fluid/tags.json`, `providers`) and recomputed. A provider
   that fails keeps its previous (stale) tags and reports `failed`; only its own concepts are affected.
   *Adopt* snapshots a provided tag into an editable tag of a user concept, with a manual assignment per
   entity.
6. **Plugins opt in to consume tags** with a manifest declaration `consumes: ["tags"]`, validated like the
   other optional manifest fields. A plugin that does not declare it is not offered tags; the Tags page
   lists the consumers. Providing needs no declaration: it is the result name `tags.provide`.
7. **Resolution lives in `fluid-core`** (`tags/`): pure, no I/O, wasm32-clean. The caller passes the
   entity facts (key, kind, name, file, parent, relation edges, workspace members). `fluid-index` reads and
   writes the file and builds the facts from the `Model`. `fluid-server` exposes it:
   `GET/PUT /api/tags` (the catalog and the definitions), `POST /api/tags/resolve` (keys to `TagRef[]`),
   `GET /api/tags/report` (counts, conflicts, orphans), `POST /api/tags/preview` (one rule),
   `POST /api/tags/assignments` (assign, unassign, exclude, include), `POST /api/tags/adopt`,
   `GET /api/tags/providers`, `PUT /api/tags/providers/{id}` and `POST /api/tags/providers/{id}/recompute`.
   The catalog lists the consumers (plugins that declared `consumes: ["tags"]`). React renders; it never resolves.
8. **Orphans.** A manual assignment or exclusion whose entity no longer exists is kept, flagged and offered
   for cleanup; it is never deleted silently.

## Consequences

- One new file in the repository and a new optional manifest field; both are additive (version 1).
- A resolve costs one pass over the entities per concept; the server computes it off the request thread. A
  benchmark (`cargo bench -p fluid-core --bench tags_resolve`) guards it.
- A plugin that provides tags and a consumer are decoupled: the kernel mediates through `TagRef`.
- Not decided here: tag-aware filtering inside Structure, and tags in the MCP tool list.
