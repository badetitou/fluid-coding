import { describe, expect, it } from 'vitest';
import { taskCommentRequestSchema } from './tasks';

describe('task comment contract', () => {
  it('trims the comment and refuses a blank one', () => {
    expect(taskCommentRequestSchema.parse({ comment: '  Rename the helper.  ' })).toEqual({
      comment: 'Rename the helper.',
    });
    expect(taskCommentRequestSchema.safeParse({ comment: '   ' }).success).toBe(false);
    expect(taskCommentRequestSchema.safeParse({}).success).toBe(false);
  });
});
