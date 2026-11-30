import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { MergeConflictFixButton } from './MergeConflictFixButton';

describe('MergeConflictFixButton', () => {
  it('is a labelled, keyboard-reachable button with a decorative icon', () => {
    const markup = renderToStaticMarkup(<MergeConflictFixButton taskKey="local:7" />);
    expect(markup).toContain('<button');
    expect(markup).toContain('aria-label="Fix merge conflict"');
    expect(markup).toContain('Fix merge conflict</span>');
    expect(markup).toContain('aria-hidden="true"');
    expect(markup).not.toContain('role="alert"');
  });
});
