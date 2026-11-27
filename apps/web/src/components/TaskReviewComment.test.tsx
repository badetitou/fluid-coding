import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskReviewComment } from './TaskReviewComment';

describe('TaskReviewComment', () => {
  it('offers a labelled box and a send button that starts disabled', () => {
    const markup = renderToStaticMarkup(<TaskReviewComment onSend={() => undefined} />);
    expect(markup).toContain('Review comment');
    expect(markup).toContain('Send to agent');
    expect(markup).toContain('disabled=""');
  });
});
