/** A review comment can be sent once it has some text beyond whitespace. */
export function canSendComment(text: string): boolean {
  return text.trim().length > 0;
}

/** Only a local task in review takes a comment: it re-runs the agent in its existing worktree. */
export function takesReviewComment(task: { source: string; status: string; branch?: string }): boolean {
  return task.source === 'local' && task.status === 'in_review' && Boolean(task.branch);
}
