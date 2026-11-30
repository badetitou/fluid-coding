export type FixRequestResult = { ok: true } | { ok: false; message: string };

/**
 * Asks the server to fix the conflict on one task through `send`. `pending` holds the task keys with a request in
 * flight: a second request for the same task is refused, so one task cannot get duplicate requests.
 * A failed send is reported with its reason and leaves nothing pending.
 */
export async function requestMergeConflictFix(
  taskKey: string,
  send: (key: string) => Promise<unknown>,
  pending: Set<string>,
): Promise<FixRequestResult> {
  if (pending.has(taskKey)) {
    return { ok: false, message: 'A fix request for this task is already pending.' };
  }
  pending.add(taskKey);
  try {
    await send(taskKey);
    return { ok: true };
  } catch (reason) {
    const message = reason instanceof Error ? reason.message : 'the fix request could not be sent';
    return { ok: false, message: `Fix request failed: ${message}` };
  } finally {
    pending.delete(taskKey);
  }
}
