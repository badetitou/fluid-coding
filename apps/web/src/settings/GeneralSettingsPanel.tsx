import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { DEFAULT_THEME_ID } from '../themes/applyTheme';
import { ThemeSelect } from '../themes/ThemeSelect';
import { DefaultAgentPicker } from './DefaultAgentPicker';
import { ForgePluginPicker } from './ForgePluginPicker';
import { LlmProviderRow } from './LlmProviderRow';
import { SegmentedRow } from './SegmentedRow';
import type { GeneralSettingsController } from './useGeneralSettings';

interface GeneralSettingsPanelProps {
  controller: GeneralSettingsController;
}

export function GeneralSettingsPanel({ controller }: GeneralSettingsPanelProps) {
  const {
    view,
    drafts,
    defaultAgent,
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
    setForgePlugin = () => undefined,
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
        <SegmentedRow
          label="Navigation bar"
          ariaLabel="Navigation bar position"
          options={[
            { value: 'left', label: 'Left', title: 'Put the navigation rail on the left' },
            { value: 'right', label: 'Right', title: 'Put the navigation rail on the right' },
          ]}
          value={railPosition}
          onChange={setRailPosition}
        />
        <SegmentedRow
          label="Changes view"
          ariaLabel="Changes view mode"
          options={[
            { value: 'list', label: 'List', title: 'One row per changed file' },
            { value: 'tree', label: 'Tree', title: 'Group files by folder' },
          ]}
          value={changesViewMode}
          onChange={setChangesViewMode}
        />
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
      <DefaultAgentPicker
        agents={view.agents}
        value={defaultAgent}
        command={view.effectiveCommand}
        onChange={select}
      />
      <ForgePluginPicker choices={view.forgePlugins} onChange={setForgePlugin} />
      <Panel title="LLM providers" subtitle="machine-level · detected from PATH">
        <ul className="llm-provider-list">
          {view.providers.map((provider) => (
            <LlmProviderRow
              key={provider.id}
              provider={provider}
              command={drafts[provider.id] ?? provider.command}
              onCommand={(value) => setCommand(provider.id, value)}
            />
          ))}
        </ul>
        <p className="settings-note">
          Overrides are stored outside the project and never write to the repository.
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
