/** Terminal-style composer: Enter sends, Shift+Enter inserts a newline, IME stays untouched. */
export function shouldSendOnEnter(key: string, shiftKey: boolean, composing: boolean): boolean {
  return key === 'Enter' && !shiftKey && !composing;
}
