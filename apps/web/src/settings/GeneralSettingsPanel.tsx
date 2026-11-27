import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { DEFAULT_THEME_ID } from '../themes/applyTheme';
import { ThemeSelect } from '../themes/ThemeSelect';
import { LlmProviderRow } from './LlmProviderRow';
import type { GeneralSettingsController } from './useGeneralSettings';

interface GeneralSettingsPanelProps {
  controller: GeneralSettingsController;
}

export function GeneralSettingsPanel({ controller }: GeneralSettingsPanelProps) {
  const {
    view,
    drafts,
    selected,
    theme,
    setTheme = () => undefined,
    railPosition = 'left',
    setRailPosition = () => undefined,
    tracing = { sessionTracing: true, captureGenAiContent: false },
    setTracing = () => undefined,
    confirmBranchDelete = true,
    setConfirmBranchDelete = () => undefined,
    changesViewMode = 'list',
    setChangesViewMode = () => undefined,
    saving,
    saved,
    error,
    select,
    setCommand,
  } = controller;
  if (!view) {
    return <p className="settings-note">Reading machine-level LLM settings…</p>;
  }
  return (
    <div className="settings-panel-stack">
      <Panel title="Appearance" subtitle="machine-level · applied as you change it">
        <ThemeSelect value={theme ?? view.theme ?? DEFAULT_THEME_ID} onChange={setTheme} />
        <div className="setting-row">
          <span>Navigation bar</span>
          <div className="segmented" role="group" aria-label="Navigation bar position">
            {(['left', 'right'] as const).map((position) => (
              <button
                key={position}
                type="button"
                className="filter-btn"
                data-active={railPosition === position}
                aria-pressed={railPosition === position}
                title={`Put the navigation rail on the ${position}`}
                onClick={() => setRailPosition(position)}
              >
                {position === 'left' ? 'Left' : 'Right'}
              </button>
            ))}
          </div>
        </div>
        <div className="setting-row">
          <span>Changes view</span>
          <div className="segmented" role="group" aria-label="Changes view mode">
            {(['list', 'tree'] as const).map((mode) => (
              <button
                key={mode}
                type="button"
                className="filter-btn"
                data-active={changesViewMode === mode}
                aria-pressed={changesViewMode === mode}
                title={mode === 'list' ? 'One row per changed file' : 'Group files by folder'}
                onClick={() => setChangesViewMode(mode)}
              >
                {mode === 'list' ? 'List' : 'Tree'}
              </button>
            ))}
          </div>
        </div>
        <p className="settings-note">
          Theme tokens come from fluid’s design system, including both badetitou modes. The choice
          applies immediately and is stored outside the project.
        </p>
      </Panel>
      <Panel title="Session analysis" subtitle="machine-level · applied as you change it">
        <label className="tracing-setting">
          <input
            type="checkbox"
            checked={tracing.sessionTracing}
            onChange={(event) => setTracing({ sessionTracing: event.target.checked })}
          />
          <span>Record local agent traces</span>
        </label>
        <label className="tracing-setting">
          <input
            type="checkbox"
            checked={tracing.captureGenAiContent}
            onChange={(event) => setTracing({ captureGenAiContent: event.target.checked })}
          />
          <span>Capture prompts and tool content</span>
        </label>
        <p className="settings-note">
          Traces are stored in <code>.fluid-coding/traces/</code> and never leave the machine. Prompt
          and tool payloads stay off unless you opt in.
        </p>
      </Panel>
      <Panel title="Branches" subtitle="machine-level · applied as you change it">
        <label className="tracing-setting">
          <input
            type="checkbox"
            checked={confirmBranchDelete}
            onChange={(event) => setConfirmBranchDelete(event.target.checked)}
          />
          <span>Do you want to confirm each time</span>
        </label>
        <p className="settings-note">
          Deleting a branch from the branch selector removes its local branch and worktree
          permanently. The remote branch is never touched.
        </p>
      </Panel>
      <Panel
        title="LLM providers"
        subtitle="machine-level · detected from PATH"
        actions={<Pill tone="accent">{view.effectiveCommand}</Pill>}
      >
        <ul className="llm-provider-list">
          {view.providers.map((provider) => (
            <LlmProviderRow
              key={provider.id}
              provider={provider}
              command={drafts[provider.id] ?? provider.command}
              selected={selected === provider.id}
              onSelect={() => select(provider.id)}
              onCommand={(value) => setCommand(provider.id, value)}
            />
          ))}
        </ul>
        <p className="settings-note">
          Selection and overrides are stored outside the project. They never change deterministic
          facts and never write to the repository.
        </p>
      </Panel>

      <div className="settings-status-bar" role="status" aria-live="polite">
        {saving ? <Pill tone="accent">Applying…</Pill> : null}
        {!saving && saved ? <Pill tone="good">Applied</Pill> : null}
      </div>
      {error ? (
        <p className="task-error" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
