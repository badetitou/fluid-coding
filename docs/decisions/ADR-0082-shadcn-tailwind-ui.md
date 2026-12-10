# ADR-0082 — The web UI is built with shadcn/ui, Tailwind and Radix

- Status: accepted
- Date: 2026-12-10
- Deciders: Benoit
- Supersedes: the 160 KiB budget of [ADR-0053](./ADR-0053-bundle-budget-ui-standardisation.md)
- Relates to: `docs/design/ui-readability-and-docking.md`, `docs/quality/performance.md`

## Context

`apps/web` carries about 1,800 lines of hand-written global CSS (`styles.css` plus per-page files) and
about 200 components that reach it through string class names (`btn`, `panel-note`, `pr-meta`…). Styles and
components are loosely linked: a rule can be dead, shared by accident, or overridden from three files. Dialogs,
menus, tabs, tooltips and switches are hand-rolled, so focus handling, keyboard use and ARIA are uneven.

## Decision

1. **Components come from shadcn/ui** (copied into `src/components/ui/`, owned by us) on **Radix** primitives,
   styled with **Tailwind v4** utilities and `class-variance-authority`. Icons are **lucide-react**.
2. **Themes stay the source of colour.** `src/tailwind.css` aliases shadcn's semantic variables
   (`--background`, `--primary`, `--border`…) to fluid's tokens in `themes/theme.css`; the machine themes,
   their contrast tests and `definitions.ts` are unchanged.
3. **One component, one place for its style.** A component's look is its Tailwind classes plus a `cva`
   variant; no new global class names. Legacy CSS sits in the `legacy` cascade layer, below utilities, and
   each migrated screen deletes the rules it no longer uses. The end state has no `styles.css`.
4. **Domain components compose `ui/` primitives** (`Panel` → `Card`, `Pill` → `Badge`, `ConfirmDialog` →
   `AlertDialog`…). Pages never import Radix directly.
5. **The initial JS budget is 220 KiB gzip** (was 160; the migration measured 203.8 KiB). Heavy overlays and routes stay lazy.
6. Still excluded: antd, CSS-in-JS runtimes. React ≤150 lines / ≤7 props still applies.

## Consequences

- Accessibility and keyboard behaviour of overlays come from Radix instead of local code.
- Utility classes in TSX are not checked by stylelint; the token rule now lives in `@theme inline`, which
  only exposes theme tokens.
- Tests that query legacy class names move to roles and text.
