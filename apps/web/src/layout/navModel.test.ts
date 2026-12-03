import { describe, expect, it } from 'vitest';
import { isMoreRoute, legacyRedirects, moreItems, settingsItem, stageItems } from './navModel';

const counts = { changedFiles: 3, proposedTags: 2 };

describe('stage navigation', () => {
  it('lists Home, Board, Review and keeps Settings apart', () => {
    expect(stageItems(counts).map((item) => item.label)).toEqual(['Home', 'Board', 'Review']);
    expect(settingsItem.to).toBe('/settings');
  });

  it('puts Tags, Teams and Plugins under More and badges proposed tags', () => {
    const items = moreItems(counts);
    expect(items.map((item) => item.label)).toEqual(['Tags', 'Teams', 'Plugins']);
    expect(items.find((item) => item.label === 'Tags')?.badge).toBe(2);
  });

  it('badges Review with the changed files', () => {
    expect(stageItems(counts).find((item) => item.label === 'Review')?.badge).toBe(3);
  });

  it('marks More current only on its own routes', () => {
    expect(isMoreRoute('/tags')).toBe(true);
    expect(isMoreRoute('/tags/x')).toBe(true);
    expect(isMoreRoute('/plugins')).toBe(true);
    expect(isMoreRoute('/review/changes')).toBe(false);
    expect(isMoreRoute('/tagsless')).toBe(false);
  });

  it('redirects every old route; review tabs come from the plugin catalog', () => {
    expect(legacyRedirects['/changes']).toBe('/review/changes');
    expect(legacyRedirects['/tasks']).toBe('/board');
    expect(legacyRedirects['/structure']).toBe('/review/structure');
  });
});
