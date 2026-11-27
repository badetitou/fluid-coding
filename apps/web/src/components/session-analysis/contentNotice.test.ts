import { describe, expect, it } from 'vitest';
import { contentNotice } from './contentNotice';

describe('contentNotice', () => {
  it('points to Settings when content capture is off', () => {
    expect(contentNotice(false)).toEqual({ kind: 'off' });
  });

  it('says the span has no content when capture is on', () => {
    expect(contentNotice(true)).toEqual({ kind: 'empty' });
  });

  it('stays neutral while the setting is unknown', () => {
    expect(contentNotice(null)).toEqual({ kind: 'unknown' });
  });
});
