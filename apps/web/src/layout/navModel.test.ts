import { describe, expect, it } from 'vitest';
import { isMoreRoute, isPhoneMoreRoute, legacyRedirects, moreItems, reviewTabs, settingsItem, stageItems } from './navModel';

const counts = { changedFiles: 3, proposedTags: 2 };

describe('stage navigation', () => {
  it('lists Home, Board, Review and keeps Settings apart', () => {
    expect(stageItems(counts).map((item) => item.label)).toEqual(['Home', 'Board', 'Review']);
    expect(settingsItem.to).toBe('/settings');
  });

  it('puts Code, Tags and Teams under More and badges proposed tags', () => {
    const items = moreItems(counts);
    expect(items.map((item) => item.label)).toEqual(['Code', 'Tags', 'Teams']);
    expect(items.find((item) => item.label === 'Tags')?.badge).toBe(2);
  });

  it('badges Review with the changed files', () => {
    expect(stageItems(counts).find((item) => item.label === 'Review')?.badge).toBe(3);
  });

  it('marks More current only on its own routes', () => {
    expect(isMoreRoute('/tags')).toBe(true);
    expect(isMoreRoute('/code/src')).toBe(true);
    expect(isMoreRoute('/review/changes')).toBe(false);
    expect(isMoreRoute('/codeless')).toBe(false);
  });

  it('marks More current on Settings for the phone bar only', () => {
    expect(isPhoneMoreRoute('/settings/agents')).toBe(true);
    expect(isPhoneMoreRoute('/tags')).toBe(true);
    expect(isPhoneMoreRoute('/board')).toBe(false);
    expect(isMoreRoute('/settings')).toBe(false);
  });

  it('keeps three review tabs and redirects every old route', () => {
    expect(reviewTabs.map((tab) => tab.label)).toEqual(['Changes', 'Structure', 'Session analysis']);
    expect(legacyRedirects['/changes']).toBe('/review/changes');
    expect(legacyRedirects['/tasks']).toBe('/board');
  });
});
