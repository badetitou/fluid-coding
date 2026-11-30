# ADR-0053 — Initial JS budget raised to 160 KB gzip for UI standardisation

- Status: accepted
- Date: 2026-11-30
- Deciders: Benoit
- Relates to: `docs/design/ui-readability-and-docking.md`, `docs/quality/performance.md`

## Context

The UI audit in `docs/design/ui-readability-and-docking.md` found that readability suffers from values that
bypass the design tokens (171 font sizes, 18 radii, hard-coded colours, text glyphs as icons) and that the
agent dock has no layout model. Standardising this may need small, headless dependencies (an icon set with
per-icon imports, a resizable-panels primitive for the dock). On 2026-11-30 the initial JS measured
149.3 KiB gzip against a 150 KiB budget, which leaves no room for any of them.

## Decision

1. **The initial JS budget is 160 KiB gzip** (`scripts/check-bundle.mjs`, `docs/quality/performance.md`).
2. **The extra 10 KiB is for UI standardisation only**: icons, a headless layout or menu primitive, and the
   dock layout model. Features keep living inside the old envelope or in lazy chunks.
3. **Still excluded:** antd and any full component framework or CSS-in-JS runtime in the coding shell
   (`AGENTS.md` rule 3, `docs/architecture.md` §8).
4. **Style lint is dev-only.** stylelint and its plugins never ship in the bundle.
5. Each PR that adds a dependency records its gzip size and the new initial total, as rule 7 of the
   performance budgets already requires.

## Consequences

- The gate stays a hard gate; only the number moves.
- If the standardisation lands under 150 KiB, the budget can be lowered back in a later ADR.
