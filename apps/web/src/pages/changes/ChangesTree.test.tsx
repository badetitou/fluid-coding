import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { FileTreeNode } from '../../mock/data';
import { ChangesTree } from './ChangesTree';

const deepPath = 'repo/apps/web/src/features/a/very/long/path/to/one-file-that-needs-ellipsis.ts';
const tree: FileTreeNode[] = [
  {
    path: 'repo/apps/web/src/features',
    label: 'repo/apps/web/src/features/',
    kind: 'folder',
    additions: 3,
    deletions: 1,
    files: 1,
    children: [
      {
        path: deepPath,
        label: 'one-file-that-needs-ellipsis.ts',
        kind: 'file',
        status: 'modified',
        additions: 3,
        deletions: 1,
        files: 1,
        children: [],
      },
    ],
  },
];

const render = (collapsed: ReadonlySet<string> = new Set()) =>
  renderToStaticMarkup(
    <ChangesTree
      nodes={tree}
      collapsed={collapsed}
      selectedPath={deepPath}
      onToggle={vi.fn()}
      onSelect={vi.fn()}
      statuses={new Map([[deepPath, 'changed']])}
      onMark={vi.fn()}
    />,
  );

describe('ChangesTree', () => {
  it('renders a collapsed folder chain as one row with the full path in its tooltip', () => {
    const html = render();
    expect(html).toContain('repo/apps/web/src/features/');
    expect(html.match(/class="file-item/g)).toHaveLength(2);
    expect(html).toContain('title="repo/apps/web/src/features"');
    expect(html).toContain('title="');
    expect(html).toContain('role="tree"');
    expect(html).toContain('aria-level="2"');
    expect(html).toContain('one-file-that-needs-ellipsis.ts');
  });

  it('hides children when the folder is collapsed and marks it as such', () => {
    const html = render(new Set(['repo/apps/web/src/features']));
    expect(html).toContain('aria-expanded="false"');
    expect(html).not.toContain('one-file-that-needs-ellipsis.ts');
    expect(html).toContain('repo/apps/web/src/features/');
  });
});
