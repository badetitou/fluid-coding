import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { TopBar } from './TopBar';

vi.mock('../app/WorkspaceDataProvider', () => ({
  useWorkspace: () => ({ repo: { remoteUrl: null } }),
}));
vi.mock('./ProjectSwitcher', () => ({ ProjectSwitcher: () => null }));
vi.mock('./ForgeLink', () => ({ ForgeLink: () => null }));
vi.mock('./ReviewSelector', () => ({ ReviewSelector: () => null }));

describe('TopBar', () => {
  // The macOS shell finds the topbar by this class to keep its controls clickable over the native drag strip.
  it('keeps the topbar hook class the macOS drag strip queries', () => {
    const html = renderToStaticMarkup(<TopBar dockOpen={false} onToggleDock={() => undefined} />);
    expect(html).toMatch(/<header class="[^"]*\btopbar\b/);
  });
});
