import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskCreateForm } from './TaskCreateForm';

describe('TaskCreateForm', () => {
  it('defaults to auto routing and offers every explicit target', () => {
    const markup = renderToStaticMarkup(
      <TaskCreateForm onSubmit={() => undefined} onCancel={() => undefined} />,
    );

    expect(markup).toContain('New issue');
    expect(markup).toContain('value="auto" selected');
    expect(markup).toContain('Auto — connected forge, else local');
    expect(markup).toContain('value="local"');
    expect(markup).toContain('value="github"');
    expect(markup).toContain('value="gitlab"');
  });
});
