import type { SetupProposal } from '@fluid-coding/contracts';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';
import type { ProposalPatch } from '../../lib/setupEdit';
import { DOCK_MODES, trustOfMode } from '../agent/modeModel';
import { Field, FieldRow } from './Field';
import { RepoProposalRows } from './RepoProposalRows';

interface ReviewBasicsProps {
  proposal: SetupProposal;
  onEdit(patch: ProposalPatch): void;
}

const taskProviders = ['local', 'github', 'gitlab'] as const;

export function ReviewBasics({ proposal, onEdit }: ReviewBasicsProps) {
  return (
    <div className="grid gap-4">
      <FieldRow>
        <Field label="Project name">
          <Input value={proposal.project.name} onChange={(event) => onEdit({ name: event.target.value })} />
        </Field>
        <Field label={proposal.kind === 'pharo' ? 'Metadata root' : 'Root path'}>
          <Input value={proposal.project.root} onChange={(event) => onEdit({ root: event.target.value })} />
        </Field>
      </FieldRow>
      <RepoProposalRows
        repos={proposal.repos}
        kind={proposal.kind}
        onChange={(repos) => onEdit({ repos })}
      />
      <FieldRow>
        <Field label="Default mode">
          <NativeSelect
            value={proposal.trust}
            onChange={(event) => onEdit({ trust: event.target.value as SetupProposal['trust'] })}
          >
            {DOCK_MODES.map((mode) => (
              <option key={mode.id} value={trustOfMode(mode.id)}>
                {mode.label}
              </option>
            ))}
          </NativeSelect>
        </Field>
        <Field label="Task provider">
          <NativeSelect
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
          </NativeSelect>
        </Field>
      </FieldRow>
    </div>
  );
}
