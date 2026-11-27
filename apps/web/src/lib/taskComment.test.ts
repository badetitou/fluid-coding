import { describe, expect, it } from 'vitest';
import { canSendComment, takesReviewComment } from './taskComment';

describe('review comment', () => {
  it('needs some text beyond whitespace', () => {
    expect(canSendComment('  ')).toBe(false);
    expect(canSendComment(' rename it ')).toBe(true);
  });

  it('is offered only for a local task in review that has a branch', () => {
    const review = { source: 'local', status: 'in_review', branch: '11-review' };
    expect(takesReviewComment(review)).toBe(true);
    expect(takesReviewComment({ ...review, status: 'in_progress' })).toBe(false);
    expect(takesReviewComment({ ...review, source: 'github' })).toBe(false);
    expect(takesReviewComment({ ...review, branch: undefined })).toBe(false);
  });
});
