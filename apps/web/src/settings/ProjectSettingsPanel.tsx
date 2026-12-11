import { projectTrustSchema } from '@fluid-coding/contracts';
import { Button } from '@/components/ui/button';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { DOCK_MODES, trustOfMode } from '../components/agent/modeModel';
import { draftFromView } from './projectModel';
import { OptionSelect, SettingLabel, SettingRow, SettingRows, SettingsNote } from './parts';
import { kvClass, ListField, ProjectError, ReconfigureLink } from './projectParts';
import { RepoList } from './RepoList';
import { ToolServersPanel } from './ToolServersPanel';
import type { ProjectSettingsController } from './useProjectSettings';

interface ProjectSettingsPanelProps {
  controller: ProjectSettingsController;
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
        <SettingsNote>
          {error ? 'Project settings are unavailable.' : 'Reading local project settings…'}
        </SettingsNote>
      </>
    );
  }
  if (!view.configured) {
    return (
      <Panel title="No project configured" subtitle="local workspace">
        <ProjectError error={error} />
        <SettingsNote>
          No project is active yet. Run setup to connect a checkout; this page never creates one.
        </SettingsNote>
        <dl className={kvClass}>
          <dt>workspace root</dt><dd><code>{view.root}</code></dd>
          <dt>data source</dt><dd>{view.dataSource}</dd>
        </dl>
        <ReconfigureLink />
      </Panel>
    );
  }

  const current = draft ?? draftFromView(view);
  return (
    <div className="grid gap-4">
      <ProjectError error={error} />
      <Panel
        title={view.name}
        subtitle="project identity · .fluid-coding/project.json"
        actions={<Pill tone="accent">{view.id}</Pill>}
      >
        <dl className={kvClass}>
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
        <RepoList
          rows={view.repos.map((repo) => ({
            key: repo.key,
            name: repo.key,
            detail: repo.path,
            extra: repo.languages.length ? repo.languages.join(', ') : 'all languages',
          }))}
        />
      </Panel>

      <ToolServersPanel />

      <Panel title="Declarations" subtitle="Project default, saved to .fluid-coding/project.json">
        <SettingRows>
          <SettingRow>
            <SettingLabel
              label="default mode"
              description="The dock opens on this mode; changing it there affects only that panel."
              htmlFor="default-mode"
            />
            <OptionSelect
              id="default-mode"
              ariaLabel="default mode"
              value={current.defaultTrust}
              options={DOCK_MODES.map((mode) => ({ id: trustOfMode(mode.id), label: mode.label }))}
              onChange={(value) => setDefaultTrust(projectTrustSchema.parse(value))}
            />
          </SettingRow>
          <ListField label="plugins" description="Comma-separated plugin ids." value={current.plugins} onChange={setPlugins} />
          <ListField
            label="task providers"
            description="Comma-separated provider ids."
            value={current.taskProviders}
            onChange={setTaskProviders}
          />
        </SettingRows>
        {view.warnings.length ? (
          <SettingsNote className="mt-2">{view.warnings.join(' ')}</SettingsNote>
        ) : null}
        <ReconfigureLink />
      </Panel>

      <div
        className="sticky bottom-0 z-10 flex flex-wrap items-center gap-2 rounded-md border border-line-soft bg-card/95 px-4 py-2.5 backdrop-blur"
        role="status"
        aria-live="polite"
      >
        <Button type="button" onClick={save} disabled={!dirty || saving}>
          {saving ? 'Saving…' : 'Save project settings'}
        </Button>
        {!saving && saved ? <Pill tone="good">Saved to manifest</Pill> : null}
        {!saving && !saved && dirty ? <Pill tone="warn" mono={false}>Unsaved changes</Pill> : null}
      </div>
    </div>
  );
}
