import type { SaveProblem } from './useTagCatalog';

/** A refused save: every problem the server found, so the marked fields and this list agree. */
export function SaveBanner({ problem }: { problem: SaveProblem }) {
  return (
    <div className="tags-banner" role="alert">
      <b>Not saved: {problem.message}</b>
      <ul className="tags-list">
        {problem.errors.map((error) => (
          <li key={`${error.subject ?? ''}${error.message}`}>
            {error.subject ? <code>{error.subject}</code> : null} {error.message}
          </li>
        ))}
      </ul>
    </div>
  );
}
