import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { ReviewState } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ReviewScopeBar } from './ReviewScopeBar';

const reviewing: ReviewState = {
  active: { branch: '14-fix-login', path: '/w/14', base: 'main', taskKey: 'local:14' },
  options: [],
};

function render(props: Partial<Parameters<typeof ReviewScopeBar>[0]>): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <ReviewScopeBar
        state={null}
        title={null}
        error={null}
        missing={null}
        leaving={false}
        onBack={() => undefined}
        {...props}
      />
    </MemoryRouter>,
  );
}

describe('ReviewScopeBar', () => {
  it('names the task and offers Back while reviewing', () => {
    const html = render({ state: reviewing, title: 'Fix login' });
    expect(html).toContain('Reviewing #14 Fix login');
    expect(html).toContain('14-fix-login');
    expect(html).toContain('>Back<');
  });

  it('shows the main checkout and a way to pick a task when nothing is scoped', () => {
    const html = render({ state: { active: null, options: [] } });
    expect(html).toContain('Reviewing the main checkout');
    expect(html).not.toContain('>Back<');
    expect(html).toContain('href="/board"');
  });

  it('shows loading, a disabled Back while leaving, and alerts', () => {
    expect(render({})).toContain('Reading the review scope');
    expect(render({ state: reviewing, leaving: true })).toContain('disabled');
    const html = render({ error: 'Boom', missing: { kind: 'task', value: 'local:9' } });
    expect(html).toContain('Boom');
    expect(html).toContain('Nothing to review for #9 yet');
    expect(html.match(/role="alert"/g)).toHaveLength(2);
  });
});
