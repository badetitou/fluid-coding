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
    saving,
    saved,
    error,
    select,
    setCommand,
    save,
  } = controller;
  if (!view) {
    return <p className="settings-note">Reading machine-level LLM settings…</p>;
  }
  return (
    <div className="settings-panel-stack">
      <Panel title="Appearance" subtitle="machine-level · applied on save">
        <ThemeSelect value={theme ?? view.theme ?? DEFAULT_THEME_ID} onChange={setTheme} />
        <p className="settings-note">
          Theme tokens come from fluid’s design system, including both badetitou modes. The choice
          is stored outside the project and applied when you save.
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

      <div className="settings-save-bar">
        <button type="button" className="btn" disabled={saving} onClick={() => void save()}>
          {saving ? 'Saving…' : 'Save general settings'}
        </button>
        {saved ? <Pill tone="good">Saved</Pill> : null}
      </div>
      {error ? (
        <p className="task-error" role="alert">
          {error}
        </p>
      ) : null}
    </div>
  );
}
