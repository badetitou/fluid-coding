import type { ReviewOption } from '@fluid-coding/contracts';
import { Button } from '@/components/ui/button';
import { MenuItemButton, MenuLabel } from './menuParts';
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
    <div className="max-h-70 overflow-y-auto overscroll-contain" role="list">
      {sections.map((section) =>
        section.items.length === 0 ? null : (
          <div key={section.title}>
            <MenuLabel>{section.title}</MenuLabel>
            {section.items.map((option) => (
              <div className="grid gap-0.5" key={`${option.kind}:${option.branch}`}>
                <div className="flex items-center gap-1.5">
                  <div className="min-w-0 flex-1">
                    <MenuItemButton
                      active={option.current}
                      disabled={option.current || busy}
                      onClick={() => onChoose(option)}
                      title={option.branch}
                      detail={option.taskKey ?? (option.kind === 'main' ? 'main checkout' : option.kind)}
                      trailing={option.ahead !== null ? <span className="text-warning">+{option.ahead}</span> : null}
                      status={busyBranch === option.branch ? 'Opening…' : option.current ? 'Reviewing' : null}
                    />
                  </div>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="shrink-0"
                    disabled={option.deleteBlocker !== null || busy}
                    aria-label={`Delete branch ${option.branch}`}
                    onClick={() => onDelete(option)}
                  >
                    {deleting === option.branch ? 'Deleting…' : 'Delete'}
                  </Button>
                </div>
                {option.deleteBlocker !== null ? (
                  <small className="px-2.5 pb-1 text-sm text-muted-foreground">
                    Cannot delete: {option.deleteBlocker}
                  </small>
                ) : null}
              </div>
            ))}
          </div>
        ),
      )}
    </div>
  );
}
