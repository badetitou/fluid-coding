import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ForgeLink } from './ForgeLink';

describe('ForgeLink', () => {
  it('renders a GitHub logo linking to the remote repo', () => {
    const html = renderToStaticMarkup(<ForgeLink remoteUrl="https://github.com/badetitou/Model.git" />);
    expect(html).toContain('href="https://github.com/badetitou/Model"');
    expect(html).toContain('aria-label="Open badetitou/Model on GitHub"');
    expect(html).toContain('data-kind="github"');
  });

  it('renders a GitLab logo for a self-managed remote', () => {
    const html = renderToStaticMarkup(<ForgeLink remoteUrl="git@gitlab.example.com:group/project.git" />);
    expect(html).toContain('href="https://gitlab.example.com/group/project"');
    expect(html).toContain('data-kind="gitlab"');
  });

  it('renders nothing without a recognised remote', () => {
    expect(renderToStaticMarkup(<ForgeLink remoteUrl={null} />)).toBe('');
    expect(renderToStaticMarkup(<ForgeLink remoteUrl="/local/checkout" />)).toBe('');
  });
});
