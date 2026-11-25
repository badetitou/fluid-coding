import type { PluginManifest, SetupGuidedInput } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { OptionCheckboxes } from './OptionCheckboxes';
import { RepoRows } from './RepoRows';

interface GuidedFormProps {
  value: SetupGuidedInput;
  plugins: readonly PluginManifest[];
  busy: boolean;
  onChange(patch: Partial<SetupGuidedInput>): void;
  onPropose(): void;
}

const trustModes = ['propose', 'edit', 'auto'] as const;
const taskProviders = ['local', 'github', 'gitlab'] as const;

export function GuidedForm({ value, plugins, busy, onChange, onPropose }: GuidedFormProps) {
  const languageOptions = [
    ...new Set(
      plugins
        .filter((plugin) => plugin.kind === 'language')
        .flatMap((plugin) => plugin.capabilities)
        .concat(value.languages),
    ),
  ].sort();
  const pluginOptions = plugins.map((plugin) => ({ value: plugin.id, label: plugin.label }));

  return (
    <Panel title="Refine by form" subtitle="the detected project is already filled in · no chat required">
      <form
        className="run-form"
        onSubmit={(event) => {
          event.preventDefault();
          onPropose();
        }}
      >
        <div className="run-row">
          <label className="field">
            Project name
            <input
              className="search-input"
              value={value.name}
              placeholder="fluid"
              onChange={(event) => onChange({ name: event.target.value })}
            />
          </label>
          <label className="field">
            Root path
            <input
              className="search-input"
              value={value.root}
              placeholder="~/dev/fluid"
              onChange={(event) => onChange({ root: event.target.value })}
            />
          </label>
        </div>
        <RepoRows repos={value.repos} onChange={(repos) => onChange({ repos })} />
        <OptionCheckboxes
          legend="Languages"
          options={languageOptions.map((language) => ({ value: language, label: language }))}
          selected={value.languages}
          onChange={(languages) => onChange({ languages })}
        />
        <OptionCheckboxes
          legend="Plugins from the registry"
          options={pluginOptions}
          selected={value.plugins}
          onChange={(selected) => onChange({ plugins: selected })}
        />
        <div className="run-row">
          <label className="field">
            Trust
            <select
              className="field-select"
              value={value.trust}
              onChange={(event) =>
                onChange({ trust: event.target.value as SetupGuidedInput['trust'] })
              }
            >
              {trustModes.map((mode) => (
                <option key={mode} value={mode}>
                  {mode}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            Task provider
            <select
              className="field-select"
              value={value.taskProvider}
              onChange={(event) =>
                onChange({
                  taskProvider: event.target.value as SetupGuidedInput['taskProvider'],
                })
              }
            >
              {taskProviders.map((provider) => (
                <option key={provider} value={provider}>
                  {provider}
                </option>
              ))}
            </select>
          </label>
        </div>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? 'Proposing…' : 'Propose setup'}
        </button>
      </form>
    </Panel>
  );
}
