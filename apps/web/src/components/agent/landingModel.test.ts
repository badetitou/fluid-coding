import { describe, expect, it } from 'vitest';
import { chooseLanding, isNearBottom } from './landingModel';

describe('chooseLanding', () => {
  it('lands on the newest message when no link is given', () => {
    expect(chooseLanding(null, ['turn-0', 'turn-1'])).toEqual({ kind: 'latest' });
    expect(chooseLanding(undefined, [])).toEqual({ kind: 'latest' });
    expect(chooseLanding('', ['turn-0'])).toEqual({ kind: 'latest' });
  });

  it('lands on the linked message when it is among the conversation messages', () => {
    expect(chooseLanding('turn-0', ['turn-0', 'turn-1', 'turn-2'])).toEqual({ kind: 'message', key: 'turn-0' });
  });

  it('falls back to the newest message when the linked message is not (yet) loaded', () => {
    expect(chooseLanding('turn-9', ['turn-0', 'turn-1'])).toEqual({ kind: 'latest' });
    expect(chooseLanding('turn-0', [])).toEqual({ kind: 'latest' });
  });
});

describe('isNearBottom', () => {
  it('is true when the view sits at the end of the content', () => {
    expect(isNearBottom({ scrollTop: 800, clientHeight: 200, scrollHeight: 1000 })).toBe(true);
  });

  it('allows a small slack below the end', () => {
    expect(isNearBottom({ scrollTop: 780, clientHeight: 200, scrollHeight: 1000 })).toBe(true);
    expect(isNearBottom({ scrollTop: 760, clientHeight: 200, scrollHeight: 1000 }, 24)).toBe(false);
    expect(isNearBottom({ scrollTop: 700, clientHeight: 200, scrollHeight: 1000 }, 100)).toBe(true);
  });

  it('is false when the user has scrolled up', () => {
    expect(isNearBottom({ scrollTop: 0, clientHeight: 200, scrollHeight: 1000 })).toBe(false);
  });

  it('is true when the content fits without scrolling', () => {
    expect(isNearBottom({ scrollTop: 0, clientHeight: 300, scrollHeight: 120 })).toBe(true);
  });
});
