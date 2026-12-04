import { projectTrustSchema } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { DOCK_MODES, trustOfMode } from '../components/agent/modeModel';
import { draftFromView } from './projectModel';
import { ToolServersPanel } from './ToolServersPanel';
import type { ProjectSettingsController } from './useProjectSettings';

interface ProjectSettingsPanelProps {
  controller: ProjectSettingsController;
}

function ReconfigureLink() {
  return (
    <a className="settings-reconfigure" href="/setup">
      Reconfigure this project
    </a>
  );
}

interface ListFieldProps {
  label: string;
  value: string;
  onChange(value: string): void;
}

function ListField({ label, value, onChange }: ListFieldProps) {
  return (
    <label className="project-setting-field">
      <span>{label}</span>
      <input type="text" aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

function ProjectError({ error }: { error: string | null }) {
  if (!error) return null;
  return (
    <p className="task-error" role="alert">
      Could not load or save project settings: {error}
    </p>
  );
}

export function ProjectSettingsPanel({ controller }: ProjectSettingsPanelProps) {
  const {
    view,
    draft,
    dirty,
    saving,
    saved,
    error,
    setDefaultTrust,
    setPlugins,
    setTaskProviders,
    save,
  } = controller;
  if (!view) {
    return (
      <>
        <ProjectError error={error} />
        <p className="settings-note">
          {error ? 'Project settings are unavailable.' : 'Reading local project settings…'}
        </p>
      </>
    );
  }
  if (!view.configured) {
    return (
      <Panel title="No project configured" subtitle="local workspace">
        <ProjectError error={error} />
        <p className="settings-note">
          No project is active yet. Run setup to connect a checkout; this page never creates one.
        </p>
        <dl className="settings-kv">
          <dt>workspace root</dt><dd><code>{view.root}</code></dd>
          <dt>data source</dt><dd>{view.dataSource}</dd>
        </dl>
        <ReconfigureLink />
      </Panel>
    );
  }

  const current = draft ?? draftFromView(view);
  return (
    <div className="settings-panel-stack">
      <ProjectError error={error} />
      <Panel
        title={view.name}
        subtitle="project identity · .fluid-coding/project.json"
        actions={<Pill tone="accent">{view.id}</Pill>}
      >
        <dl className="settings-kv">
          <dt>root</dt><dd><code>{view.root}</code></dd>
          <dt>data source</dt>
          <dd>
            <Pill tone={view.dataSource === 'real' ? 'good' : 'warn'} mono={false}>
              {view.dataSource}
            </Pill>
          </dd>
        </dl>
      </Panel>

      <Panel title="Repositories" subtitle={`${view.repos.length} declared`}>
        <ul className="settings-repo-list">
          {view.repos.map((repo) => (
            <li key={repo.key}>
              <code>{repo.key}</code>
              <span>{repo.path}</span>
              <span>{repo.languages.length ? repo.languages.join(', ') : 'all languages'}</span>
            </li>
          ))}
        </ul>
      </Panel>

      <ToolServersPanel />

      <Panel title="Declarations" subtitle="project default · explicit save">
        <label className="project-setting-field">
          <span>default mode</span>
          <select
            aria-label="default mode"
            value={current.defaultTrust}
            onChange={(event) => setDefaultTrust(projectTrustSchema.parse(event.target.value))}
          >
            {DOCK_MODES.map((mode) => (
              <option key={mode.id} value={trustOfMode(mode.id)}>
                {mode.label}
              </option>
            ))}
          </select>
        </label>
        <ListField label="plugins" value={current.plugins} onChange={setPlugins} />
        <ListField label="task providers" value={current.taskProviders} onChange={setTaskProviders} />
        <p className="settings-note">
          Comma-separated lists. Tags are preserved from the manifest; the dock opens on this mode, and
          changing it there affects only that panel. Saving rewrites <code>.fluid-coding/project.json</code>.
        </p>
        <div className="settings-status-bar">
          <button type="button" className="btn btn-primary" onClick={save} disabled={!dirty || saving}>
            {saving ? 'Saving…' : 'Save project settings'}
          </button>
          {!saving && saved ? <Pill tone="good">Saved to manifest</Pill> : null}
        </div>
        {view.warnings.length ? (
          <p className="settings-note">{view.warnings.join(' ')}</p>
        ) : null}
        <ReconfigureLink />
      </Panel>
    </div>
  );
}
