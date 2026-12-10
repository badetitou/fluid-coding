import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ActionNotice } from './ActionNotice';

describe('ActionNotice', () => {
  it('shows the failure reason as an alert, and nothing without one', () => {
    const markup = renderToStaticMarkup(
      <ActionNotice message="Only tasks in review can be merged." onDismiss={() => undefined} />,
    );
    expect(markup).toContain('aria-label="Dismiss notification"');
    expect(markup).toContain('role="alert"');
    expect(markup).toContain('Only tasks in review can be merged.');
    expect(renderToStaticMarkup(<ActionNotice message={null} onDismiss={() => undefined} />)).toBe('');
  });
});
