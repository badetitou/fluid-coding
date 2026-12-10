import { Plus, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Field } from './Field';
import type { ProjectKind, SetupRepoProposal } from '@fluid-coding/contracts';

interface RepoProposalRowsProps {
  repos: SetupRepoProposal[];
  kind: ProjectKind;
  onChange(repos: SetupRepoProposal[]): void;
}

export function RepoProposalRows({ repos, kind, onChange }: RepoProposalRowsProps) {
  const update = (index: number, patch: Partial<SetupRepoProposal>) =>
    onChange(repos.map((repo, position) => (position === index ? { ...repo, ...patch } : repo)));

  return (
    <div role="group" aria-label="Proposed repositories">
      <p className="mb-2 text-sm text-muted-foreground">Repositories</p>
      {repos.map((repo, index) => (
        <div className="mb-2 flex flex-wrap items-end gap-2 max-sm:flex-col max-sm:items-stretch" key={index}>
          <Field label="Key">
            <Input
                aria-label={`Proposed repository ${index + 1} key`}
              value={repo.repoKey}
              onChange={(event) => update(index, { repoKey: event.target.value })}
            />
          </Field>
          {repo.remoteUrl ? (
            <Field label="Remote URL">
              <Input
                aria-label={`Proposed repository ${index + 1} remote URL`}
                value={repo.remoteUrl}
                readOnly
              />
            </Field>
          ) : (
            <Field label="Path">
              <Input
                aria-label={`Proposed repository ${index + 1} path`}
                value={repo.path ?? ''}
                onChange={(event) => update(index, { path: event.target.value })}
              />
            </Field>
          )}
          <Field label="Languages">
            <Input
                aria-label={`Proposed repository ${index + 1} languages`}
              value={repo.languages.join(', ')}
              onChange={(event) =>
                update(index, {
                  languages: event.target.value
                    .split(',')
                    .map((language) => language.trim())
                    .filter(Boolean),
                })
              }
            />
          </Field>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-label={`Remove repository ${index + 1}`}
            disabled={repos.length === 1}
            onClick={() => onChange(repos.filter((_, position) => position !== index))}
          >
            <Trash2 aria-hidden="true" />
            Remove
          </Button>
        </div>
      ))}
      <Button
        type="button"
        variant="outline"
        size="sm"
        disabled={kind === 'pharo'}
        onClick={() => onChange([...repos, { repoKey: '', path: '.', languages: [] }])}
      >
        <Plus aria-hidden="true" />
        Add repository
      </Button>
    </div>
  );
}
