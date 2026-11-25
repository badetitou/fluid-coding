import type { DetectedWorkspace, WorkspaceSource } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { Pill, type PillTone } from '../Pill';

interface DetectedProjectPanelProps {
  workspace: DetectedWorkspace;
}

const sourceLabels: Record<WorkspaceSource, string> = {
  env: 'launch directory (FLUID_WORKSPACE)',
  currentDir: 'current directory',
  gitRoot: 'git root',
  manifest: '.fluid-coding/project.json',
};

export function DetectedProjectPanel({ workspace }: DetectedProjectPanelProps) {
  const gitTone: PillTone = workspace.gitRoot ? 'good' : 'warn';
  const configTone: PillTone = workspace.configured ? 'good' : 'muted';
  return (
    <Panel
      title="Detected local project"
      subtitle={sourceLabels[workspace.source]}
      actions={<Pill tone="accent" mono={false}>connected to this workspace</Pill>}
    >
      <dl className="kv-list">
        <div className="kv">
          <dt>name</dt>
          <dd><strong>{workspace.name}</strong></dd>
        </div>
        <div className="kv">
          <dt>root</dt>
          <dd><code>{workspace.root}</code></dd>
        </div>
        <div className="kv">
          <dt>checkout</dt>
          <dd><Pill tone={gitTone} dot>{workspace.gitRoot ? 'git root found' : 'no .git found'}</Pill></dd>
        </div>
        <div className="kv">
          <dt>manifest</dt>
          <dd>
            <Pill tone={configTone} dot>
              {workspace.configured ? 'project.json found' : 'not configured yet'}
            </Pill>
          </dd>
        </div>
      </dl>
      <p className="panel-note">Repositories found by the deterministic scan:</p>
      <ul className="detected-repos">
        {workspace.repoPaths.map((path) => (
          <li key={path}><code>{path}</code></li>
        ))}
      </ul>
      <p className="panel-note">
        Chat text can refine wording and choices, but this root and these repositories come from the
        filesystem. Nothing is written until you apply.
      </p>
    </Panel>
  );
}
