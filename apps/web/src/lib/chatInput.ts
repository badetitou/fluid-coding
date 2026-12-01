/**
 * A chat field once the server confirmed a send: emptied when it still holds the sent message, kept as
 * is when the user typed something else meanwhile. A failed send never calls this, so nothing is lost.
 */
export function clearSentText(current: string, sent: string): string {
  return current.trim() === sent.trim() ? '' : current;
}
