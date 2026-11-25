# Settings: General vs Project

Settings are split by scope. The split is deliberate: an LLM choice is a property of the machine,
while repos, trust and plugins are properties of a local checkout.

## General settings (machine-level)

The **General** tab manages the LLM providers available on this machine:

| id | label | default command |
| --- | --- | --- |
| `opencode` | opencode | `opencode` |
| `codex` | Codex | `codex` |
| `claude` | Claude | `claude` |
| `copilot` | Copilot | `copilot` |

- **Autodetection** is a deterministic `PATH` lookup of the first token of the effective command.
  It does not spawn a process, run a shell or call the network. A path is reported only when it is
  a file with an executable bit (on Unix); directories and non-executable files are ignored.
- **Overrides** replace the default command for one provider. Commands are plain argv tokens:
  blank values and shell metacharacters (`; & | $ \` newlines quotes `< >`) are rejected.
- **Selection** chooses the provider whose effective command is shown; with no selection the
  effective command is the documented default `claude -p`.
- **Storage**: `<home>/.fluid-coding/general-settings.json`, version `1`, with `selected`,
  `commands`, `theme` and `railPosition`. `<home>` is `FLUID_CODING_HOME`, otherwise `HOME`, with
  `<FLUID_WORKSPACE>/.fluid-home` and `./.fluid-home` as last-resort fallbacks
  ([ADR-0022](./decisions/ADR-0022-general-settings-home.md)). This keeps machine-level settings out
  of checkouts and out of the process working directory, which is read-only when the macOS app is
  launched from Finder. The path is resolved once at startup. A missing or invalid file falls back
  to defaults; writes are atomic (temp file + rename) and contain no secrets.
- Endpoints: `GET /api/settings/general` and `PATCH /api/settings/general`. Nothing is written
  until the user presses **Save general settings**.

Selecting a provider or changing a command never changes deterministic facts, never re-indexes a
repo and never writes to the repository.

## Themes

General settings also choose the interface theme. Six built-in themes are available:

| id | mode | source |
| --- | --- | --- |
| `fluid-dark` | dark | fluid-coding's original workbench palette |
| `badetitou-light` | light | fluid's `badetitou` design tokens |
| `badetitou-dark` | dark | fluid's `badetitou` design tokens |
| `solarized-light` | light | fluid's Solarized theme |
| `solarized-dark` | dark | fluid's Solarized theme |
| `high-contrast` | dark/light | fluid's high-contrast theme, following the OS preference |

- Theme tokens are ported from `badetitou/model`'s companion design system in `fluid`; the CSS
  variables in `styles.css` are remapped through `data-theme` on `<html>`.
- The choice is stored in `general-settings.json` as `theme` and applied when you save. No
  repository file is touched.

## Project settings (local checkout)

The **Project** tab is a read-only view of the currently active project declared in
`.fluid-coding/project.json` in the project root:

- identity (`id`, `name`, `root`);
- repositories (`key`, relative `path`, `languages`);
- default trust (`propose`, `edit` or `auto`);
- enabled plugins and task providers;
- data source (`real` for an indexed project, `demo` before setup);
- warnings produced while loading the workspace.

When no project is configured, the tab says so honestly: it shows the workspace root and data
source rather than inventing a project. To create or change the declaration, use the quiet
**Reconfigure this project** link, which opens `/setup`. Setup is the only place that applies a
project proposal to the filesystem. The read endpoint is `GET /api/settings/project`.

## What is not here

Language providers, forge accounts and performance budgets belong to their own surfaces. General
settings contain only LLM provider management and themes; project settings do not contain
machine-level secrets or overrides.
