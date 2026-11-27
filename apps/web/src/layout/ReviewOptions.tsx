import type { ReviewOption } from '@fluid-coding/contracts';
import { groupReviewOptions } from './reviewModel';

interface ReviewOptionsProps {
  options: ReviewOption[];
  busyBranch: string | null;
  onChoose: (option: ReviewOption) => void;
}

const sectionTitles = {
  tasks: 'Task worktrees',
  worktrees: 'Worktrees',
  branches: 'Branches',
} as const;

/** The branch list of the review menu, grouped by where each branch is checked out. */
export function ReviewOptions({ options, busyBranch, onChoose }: ReviewOptionsProps) {
  const groups = groupReviewOptions(options);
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
              <button
                type="button"
                className="project-menu-item"
                data-active={option.current}
                disabled={option.current || busyBranch !== null}
                onClick={() => onChoose(option)}
                key={`${option.kind}:${option.branch}`}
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
            ))}
          </div>
        ),
      )}
    </div>
  );
}
