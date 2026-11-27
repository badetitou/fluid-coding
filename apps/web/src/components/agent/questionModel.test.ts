import { describe, expect, it } from 'vitest';
import type { AgentQuestionItem } from '@fluid-coding/contracts';
import { buildAnswer, isComplete, pickOption, typeCustom, type Selections } from './questionModel';

const opts = [{ value: 'a', label: 'A', description: '' }, { value: 'b', label: 'B', description: '' }];
const single: AgentQuestionItem = { key: 's', header: 'H', question: 'Q', options: opts, multiple: false, custom: true };
const multi: AgentQuestionItem = { ...single, key: 'm', multiple: true };

describe('questionModel', () => {
  it('single choice yields one string and replaces typed text', () => {
    let s: Selections = typeCustom({}, single, 'mine');
    s = pickOption(s, single, 'a');
    s = pickOption(s, single, 'b');
    expect(buildAnswer('q', [single], s)?.answer).toEqual({ s: 'b' });
  });

  it('typing replaces a picked option for single choice', () => {
    const s = typeCustom(pickOption({}, single, 'a'), single, ' mine ');
    expect(buildAnswer('q', [single], s)?.answer).toEqual({ s: 'mine' });
  });

  it('multiple toggles and appends custom text', () => {
    let s = pickOption(pickOption({}, multi, 'a'), multi, 'b');
    s = pickOption(s, multi, 'a');
    s = typeCustom(s, multi, 'extra');
    expect(buildAnswer('q', [multi], s)).toEqual({ questionId: 'q', answer: { m: ['b', 'extra'] } });
  });

  it('is incomplete until every item has an answer; blank text does not count', () => {
    const items = [single, multi];
    expect(isComplete(items, {})).toBe(false);
    const s = typeCustom(pickOption({}, single, 'a'), multi, '   ');
    expect(isComplete(items, s)).toBe(false);
    expect(buildAnswer('q', items, s)).toBeNull();
    expect(isComplete(items, pickOption(s, multi, 'b'))).toBe(true);
  });

  it('ignores typed text when the item is not custom', () => {
    const fixed = { ...single, custom: false };
    expect(isComplete([fixed], typeCustom({}, fixed, 'x'))).toBe(false);
  });
});
