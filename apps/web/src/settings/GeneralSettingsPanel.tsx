import { Pill } from '../components/Pill';
import { DEFAULT_THEME_ID } from '../themes/applyTheme';
import { AgentsProvidersPanel } from './AgentsProvidersPanel';
import { AppearancePanel, ChangesPanel } from './AppearancePanel';
import { ForgePluginPicker } from './ForgePluginPicker';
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
    cleanupClosedIssueBranches = true,
    setCleanupClosedIssueBranches = () => undefined,
    changesViewMode = 'list',
    setChangesViewMode = () => undefined,
    setForgePlugin = () => undefined,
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
      />
      <ChangesPanel mode={changesViewMode} onMode={setChangesViewMode} />
      <SessionAnalysisPanel tracing={tracing} onTracing={setTracing} />
      <BranchesPanel
        confirm={confirmBranchDelete}
        onConfirm={setConfirmBranchDelete}
        cleanupOnClose={cleanupClosedIssueBranches}
        onCleanupOnClose={setCleanupClosedIssueBranches}
      />
      <AgentsProvidersPanel
        agents={view.agents}
        defaultAgent={defaultAgent}
        command={view.effectiveCommand}
        providers={view.providers}
        drafts={drafts}
        onSelect={select}
        onCommand={setCommand}
      />
      <ForgePluginPicker choices={view.forgePlugins} onChange={setForgePlugin} />
      {error ? <SettingsError>{error}</SettingsError> : null}
    </div>
  );
}

/** The one autosave badge of the General view, shown in the page header. */
export function GeneralStatusBadge({ saving, saved }: { saving: boolean; saved: boolean }) {
  return (
    <span role="status" aria-live="polite">
      {saving ? (
        <Pill tone="accent" mono={false}>Applying…</Pill>
      ) : (
        <Pill tone={saved ? 'good' : 'muted'} mono={false}>
          {saved ? 'Applied' : 'Applied as you change it'}
        </Pill>
      )}
    </span>
  );
}
