import type { TaskIntakeDraft, TaskIntakeSetItem } from '@fluid-coding/contracts';
import { TaskDraftCard } from './TaskDraftCard';
import { TaskSetCard } from './TaskSetCard';

interface ProposalCardProps {
  draft: TaskIntakeDraft | null;
  set: TaskIntakeSetItem[];
  /** True while the proposal is being created: its buttons wait. */
  busy: boolean;
  onCreate(): void;
  onDiscard(): void;
}

/** The proposal on screen: a single draft, or the whole set of linked issues (#99). */
export function ProposalCard({ draft, set, busy, onCreate, onDiscard }: ProposalCardProps) {
  if (set.length > 0) {
    return <TaskSetCard items={set} busy={busy} onCreate={onCreate} onDiscard={onDiscard} />;
  }
  if (draft) {
    return <TaskDraftCard draft={draft} busy={busy} onCreate={onCreate} onDiscard={onDiscard} />;
  }
  return null;
}
