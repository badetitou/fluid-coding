import type { ProjectSettingsView } from '@fluid-coding/contracts';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';

interface ProjectSettingsPanelProps {
  view: ProjectSettingsView | null;
  error?: string | null;
}

function ReconfigureLink() {
  return (
    <a className="settings-reconfigure" href="/setup">
      Reconfigure this project
    </a>
  );
}

function ProjectError({ error }: { error: string | null }) {
  if (!error) return null;
  return (
    <p className="task-error" role="alert">
      Could not read project settings: {error}
    </p>
  );
}

export function ProjectSettingsPanel({ view, error = null }: ProjectSettingsPanelProps) {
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
          <dt>workspace root</dt>
          <dd>
            <code>{view.root}</code>
          </dd>
          <dt>data source</dt>
          <dd>{view.dataSource}</dd>
        </dl>
        <ReconfigureLink />
      </Panel>
    );
  }

  return (
    <div className="settings-panel-stack">
      <ProjectError error={error} />
      <Panel
        title={view.name}
        subtitle="project identity · .fluid-coding/project.json"
        actions={<Pill tone="accent">{view.id}</Pill>}
      >
        <dl className="settings-kv">
          <dt>root</dt>
          <dd>
            <code>{view.root}</code>
          </dd>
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

      <Panel title="Declarations" subtitle="project default, not a decision taken by the LLM">
        <dl className="settings-kv">
          <dt>default trust</dt>
          <dd>{view.defaultTrust}</dd>
          <dt>plugins</dt>
          <dd>{view.plugins.length ? view.plugins.join(', ') : 'none'}</dd>
          <dt>task providers</dt>
          <dd>{view.taskProviders.length ? view.taskProviders.join(', ') : 'none'}</dd>
        </dl>
        {view.warnings.length ? (
          <p className="settings-note">{view.warnings.join(' ')}</p>
        ) : null}
        <ReconfigureLink />
      </Panel>
    </div>
  );
}
