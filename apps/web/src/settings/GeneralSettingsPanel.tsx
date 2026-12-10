import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { DEFAULT_THEME_ID } from '../themes/applyTheme';
import { AppearancePanel } from './AppearancePanel';
import { DefaultAgentPicker } from './DefaultAgentPicker';
import { ForgePluginPicker } from './ForgePluginPicker';
import { LlmProviderRow } from './LlmProviderRow';
import { SettingsError, SettingsNote } from './parts';
import { BranchesPanel, SessionAnalysisPanel } from './PrivacyPanels';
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
    return <SettingsNote>Reading machine-level LLM settings…</SettingsNote>;
  }
  return (
    <div className="grid gap-4">
      <AppearancePanel
        theme={theme ?? view.theme ?? DEFAULT_THEME_ID}
        onTheme={setTheme}
        railPosition={railPosition}
        onRailPosition={setRailPosition}
        changesViewMode={changesViewMode}
        onChangesViewMode={setChangesViewMode}
      />
      <SessionAnalysisPanel tracing={tracing} onTracing={setTracing} />
      <BranchesPanel confirm={confirmBranchDelete} onConfirm={setConfirmBranchDelete} />
      <DefaultAgentPicker
        agents={view.agents}
        value={defaultAgent}
        command={view.effectiveCommand}
        onChange={select}
      />
      <ForgePluginPicker choices={view.forgePlugins} onChange={setForgePlugin} />
      <Panel title="LLM providers" subtitle="machine-level · detected from PATH">
        <ul className="m-0 grid list-none p-0">
          {view.providers.map((provider) => (
            <LlmProviderRow
              key={provider.id}
              provider={provider}
              command={drafts[provider.id] ?? provider.command}
              onCommand={(value) => setCommand(provider.id, value)}
            />
          ))}
        </ul>
        <SettingsNote className="mt-1.5">
          Overrides are stored outside the project and never write to the repository.
        </SettingsNote>
      </Panel>

      <div className="flex min-h-6 items-center gap-2" role="status" aria-live="polite">
        {saving ? <Pill tone="accent">Applying…</Pill> : null}
        {!saving && saved ? <Pill tone="good">Applied</Pill> : null}
      </div>
      {error ? <SettingsError>{error}</SettingsError> : null}
    </div>
  );
}
