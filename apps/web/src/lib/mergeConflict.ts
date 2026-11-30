/** The task status a merge conflict puts a task in. The status is set elsewhere; the web only reads it. */
export const MERGE_CONFLICT_STATUS = 'merge_conflict';

/** The request the fix button posts to the task's chat. The chat acts on it at once, with no plan step. */
export const FIX_CONFLICT_REQUEST =
  'Fix the merge conflict on this task branch: merge the base branch in, resolve every conflicting file, run the brief checks, and commit the resolution on this branch.';

/** The fix button is offered only on a task whose status is a merge conflict. */
export function takesMergeConflictFix(task: { status: string }): boolean {
  return task.status === MERGE_CONFLICT_STATUS;
}

export type FixRequestResult = { ok: true } | { ok: false; message: string };

/**
 * Posts the fix request for one task through `send`. `pending` holds the task keys with a request in
 * flight: a second request for the same task is refused, so one task cannot get duplicate requests.
 * A failed send is reported with its reason and leaves nothing pending.
 */
export async function requestMergeConflictFix(
  taskKey: string,
  send: (key: string, text: string) => Promise<unknown>,
  pending: Set<string>,
): Promise<FixRequestResult> {
  if (pending.has(taskKey)) {
    return { ok: false, message: 'A fix request for this task is already pending.' };
  }
  pending.add(taskKey);
  try {
    await send(taskKey, FIX_CONFLICT_REQUEST);
    return { ok: true };
  } catch (reason) {
    const message = reason instanceof Error ? reason.message : 'the fix request could not be sent';
    return { ok: false, message: `Fix request failed: ${message}` };
  } finally {
    pending.delete(taskKey);
  }
}
