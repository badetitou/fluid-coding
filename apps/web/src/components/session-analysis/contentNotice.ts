/** What the inspector says when a span has no captured content. */
export type ContentNotice =
  | { kind: 'off' }
  | { kind: 'empty' }
  | { kind: 'unknown' };

/**
 * Pure: `captureContent` is the General setting (`null` while it is still loading or unreadable).
 * When capture is off, the notice points to Settings instead of only describing the cause.
 */
export function contentNotice(captureContent: boolean | null): ContentNotice {
  if (captureContent === false) return { kind: 'off' };
  if (captureContent === true) return { kind: 'empty' };
  return { kind: 'unknown' };
}
