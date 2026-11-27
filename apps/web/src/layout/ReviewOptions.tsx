import type { ReviewOption } from '@fluid-coding/contracts';
import { groupReviewOptions } from './reviewModel';

interface ReviewOptionsProps {
  options: ReviewOption[];
  busyBranch: string | null;
  /** The branch whose deletion is running, if any. */
  deleting: string | null;
  onChoose: (option: ReviewOption) => void;
  onDelete: (option: ReviewOption) => void;
}

const sectionTitles = {
  tasks: 'Task worktrees',
  worktrees: 'Worktrees',
  branches: 'Branches',
} as const;

/** The branch list of the review menu, grouped by where each branch is checked out. */
export function ReviewOptions({ options, busyBranch, deleting, onChoose, onDelete }: ReviewOptionsProps) {
  const groups = groupReviewOptions(options);
  const busy = busyBranch !== null || deleting !== null;
  const sections = [
    { title: 'Main checkout', items: groups.main ? [groups.main] : [] },
    { title: sectionTitles.tasks, items: groups.tasks },
    { title: sectionTitles.worktrees, items: groups.worktrees },
    { title: sectionTitles.branches, items: groups.branches },
  ];
  return (
    <div className="project-menu-list">
      {sections.map((section) =>
        section.items.length === 0 ? null : (
          <div key={section.title}>
            <p className="project-menu-label">{section.title}</p>
            {section.items.map((option) => (
              <div className="review-option" key={`${option.kind}:${option.branch}`}>
                <div className="review-option-row">
                  <button
                    type="button"
                    className="project-menu-item"
                    data-active={option.current}
                    disabled={option.current || busy}
                    onClick={() => onChoose(option)}
                  >
                    <span>
                      <b>{option.branch}</b>
                      <small>
                        {option.taskKey ?? (option.kind === 'main' ? 'main checkout' : option.kind)}
                      </small>
                    </span>
                    {option.ahead !== null ? <span className="branch-ahead">+{option.ahead}</span> : null}
                    {busyBranch === option.branch ? <span className="project-active">Opening…</span> : null}
                    {option.current ? <span className="project-active">Reviewing</span> : null}
                  </button>
                  <button
                    type="button"
                    className="btn btn-small review-option-delete"
                    disabled={option.deleteBlocker !== null || busy}
                    aria-label={`Delete branch ${option.branch}`}
                    onClick={() => onDelete(option)}
                  >
                    {deleting === option.branch ? 'Deleting…' : 'Delete'}
                  </button>
                </div>
                {option.deleteBlocker !== null ? (
                  <small className="review-option-reason">Cannot delete: {option.deleteBlocker}</small>
                ) : null}
              </div>
            ))}
          </div>
        ),
      )}
    </div>
  );
}
