import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockSetupProposal } from '../../lib/setupMock';
import { ReviewBasics } from './ReviewBasics';

const proposal = mockSetupProposal({
  mode: 'guided',
  guided: {
    name: 'fluid',
    root: '~/dev/fluid',
    kind: 'local',
    repos: [{ repoKey: 'fluid', path: '.' }],
    languages: [],
    plugins: [],
    trust: 'task',
    taskProvider: 'local',
  },
});

describe('ReviewBasics', () => {
  it('names the default mode with the dock labels, in the dock order', () => {
    const markup = renderToStaticMarkup(<ReviewBasics proposal={proposal} onEdit={() => undefined} />);
    expect(markup).toContain('Default mode');
    const labels = [...markup.matchAll(/<option value="(task|ask|auto)"[^>]*>([^<]+)</g)]
      .map((match) => `${match[1]}=${match[2]}`);
    expect(labels).toEqual(['auto=auto', 'ask=Ask', 'task=Create a task']);
  });
});
