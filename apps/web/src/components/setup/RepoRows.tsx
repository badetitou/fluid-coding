import type { SetupRepoInput } from '@fluid-coding/contracts';

interface RepoRowsProps {
  repos: SetupRepoInput[];
  onChange(repos: SetupRepoInput[]): void;
}

export function RepoRows({ repos, onChange }: RepoRowsProps) {
  const update = (index: number, patch: Partial<SetupRepoInput>) =>
    onChange(repos.map((repo, position) => (position === index ? { ...repo, ...patch } : repo)));

  return (
    <div role="group" aria-label="Repositories">
      <p className="eyebrow">Repositories</p>
      {repos.map((repo, index) => (
        <div className="run-row" key={index}>
          <label className="field">
            Key
            <input
              className="search-input"
              aria-label={`Repository ${index + 1} key`}
              value={repo.repoKey}
              onChange={(event) => update(index, { repoKey: event.target.value })}
            />
          </label>
          <label className="field">
            Path
            <input
              className="search-input"
              aria-label={`Repository ${index + 1} path`}
              value={repo.path}
              onChange={(event) => update(index, { path: event.target.value })}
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
        onClick={() => onChange([...repos, { repoKey: '', path: '.' }])}
      >
        Add repository
      </button>
    </div>
  );
}
