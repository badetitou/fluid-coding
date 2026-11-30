import type { SetupRepoProposal } from '@fluid-coding/contracts';

interface RepoProposalRowsProps {
  repos: SetupRepoProposal[];
  onChange(repos: SetupRepoProposal[]): void;
}

export function RepoProposalRows({ repos, onChange }: RepoProposalRowsProps) {
  const update = (index: number, patch: Partial<SetupRepoProposal>) =>
    onChange(repos.map((repo, position) => (position === index ? { ...repo, ...patch } : repo)));

  return (
    <div role="group" aria-label="Proposed repositories">
      <p className="eyebrow">Repositories</p>
      {repos.map((repo, index) => (
        <div className="run-row" key={index}>
          <label className="field">
            Key
            <input
              className="search-input"
              aria-label={`Proposed repository ${index + 1} key`}
              value={repo.repoKey}
              onChange={(event) => update(index, { repoKey: event.target.value })}
            />
          </label>
          <label className="field">
            Path
            <input
              className="search-input"
              aria-label={`Proposed repository ${index + 1} path`}
              value={repo.path ?? ''}
              onChange={(event) => update(index, { path: event.target.value })}
            />
          </label>
          <label className="field">
            Languages
            <input
              className="search-input"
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
          </label>
          <button
            type="button"
            className="btn btn-small"
            disabled={repos.length === 1}
            onClick={() => onChange(repos.filter((_, position) => position !== index))}
          >
            Remove
          </button>
        </div>
      ))}
      <button
        type="button"
        className="btn btn-small"
        onClick={() => onChange([...repos, { repoKey: '', path: '.', languages: [] }])}
      >
        Add repository
      </button>
    </div>
  );
}
