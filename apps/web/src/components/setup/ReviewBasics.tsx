import type { SetupProposal } from '@fluid-coding/contracts';
import type { ProposalPatch } from '../../lib/setupEdit';
import { RepoProposalRows } from './RepoProposalRows';

interface ReviewBasicsProps {
  proposal: SetupProposal;
  onEdit(patch: ProposalPatch): void;
}

const trustModes = ['propose', 'edit', 'auto'] as const;
const taskProviders = ['local', 'github', 'gitlab'] as const;

export function ReviewBasics({ proposal, onEdit }: ReviewBasicsProps) {
  return (
    <div className="run-form">
      <div className="run-row">
        <label className="field">
          Project name
          <input
            className="search-input"
            value={proposal.project.name}
            onChange={(event) => onEdit({ name: event.target.value })}
          />
        </label>
        <label className="field">
          {proposal.kind === 'pharo' ? 'Metadata root' : 'Root path'}
          <input
            className="search-input"
            value={proposal.project.root}
            onChange={(event) => onEdit({ root: event.target.value })}
          />
        </label>
      </div>
      <RepoProposalRows
        repos={proposal.repos}
        kind={proposal.kind}
        onChange={(repos) => onEdit({ repos })}
      />
      <div className="run-row">
        <label className="field">
          Trust
          <select
            className="field-select"
            value={proposal.trust}
            onChange={(event) => onEdit({ trust: event.target.value as SetupProposal['trust'] })}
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
            value={proposal.taskProvider}
            onChange={(event) =>
              onEdit({ taskProvider: event.target.value as SetupProposal['taskProvider'] })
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
    </div>
  );
}
