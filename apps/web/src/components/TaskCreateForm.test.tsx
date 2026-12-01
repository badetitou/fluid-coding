import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskCreateForm } from './TaskCreateForm';

describe('TaskCreateForm', () => {
  const markup = renderToStaticMarkup(<TaskCreateForm onSubmit={() => undefined} onCancel={() => undefined} />);

  it('defaults to auto routing and offers every explicit target', () => {
    expect(markup).toContain('Write an issue');
    expect(markup).toContain('value="auto" selected');
    expect(markup).toContain('Auto — connected forge, else local');
    expect(markup).toContain('value="local"');
    expect(markup).toContain('value="github"');
    expect(markup).toContain('value="gitlab"');
  });

  it('keeps the manual fields and no longer carries an agent chat (it lives in the agent panel)', () => {
    expect(markup).toContain('Outcome');
    expect(markup).toContain('Body');
    expect(markup).not.toContain('Explain with the agent');
  });
});
