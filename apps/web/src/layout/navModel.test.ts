import { describe, expect, it } from 'vitest';
import { isMoreRoute, legacyRedirects, moreItems, settingsItem, stageItems } from './navModel';

const counts = { changedFiles: 3 };

describe('stage navigation', () => {
  it('lists Home, Board, Review and keeps Settings apart', () => {
    expect(stageItems(counts).map((item) => item.label)).toEqual(['Home', 'Board', 'Review', 'AI review']);
    expect(settingsItem.to).toBe('/settings');
  });

  it('puts Tags and Plugins under More; the map is a review tab', () => {
    expect(moreItems().map((item) => item.label)).toEqual(['Tags', 'Plugins']);
  });

  it('badges Review with the changed files', () => {
    expect(stageItems(counts).find((item) => item.label === 'Review')?.badge).toBe(3);
  });

  it('marks More current only on its own routes', () => {
    expect(isMoreRoute('/tags')).toBe(true);
    expect(isMoreRoute('/plugins')).toBe(true);
    expect(isMoreRoute('/plugins/x')).toBe(true);
    expect(isMoreRoute('/map')).toBe(false);
    expect(isMoreRoute('/review/changes')).toBe(false);
    expect(isMoreRoute('/pluginsless')).toBe(false);
  });

  it('redirects every old route; review tabs come from the plugin catalog', () => {
    expect(legacyRedirects['/changes']).toBe('/review/changes');
    expect(legacyRedirects['/tasks']).toBe('/board');
    expect(legacyRedirects['/map']).toBe('/review/architectural-map');
    expect(legacyRedirects['/analysis']).toBe('/ai-review/session-analysis');
  });
});
