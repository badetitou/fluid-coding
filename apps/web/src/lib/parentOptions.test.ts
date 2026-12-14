import { describe, expect, it } from 'vitest';
import type { Task } from '@fluid-coding/contracts';
import { optionsWithSelected, parentOptions } from './parentOptions';
import { analysisParams, parseAnalysisQuery, setParent } from './analysisQuery';

const task = (key: string, children: string[]) => ({ key, title: `T ${key}`, children }) as unknown as Task;

describe('parentOptions', () => {
  it('keeps only tasks with sub-tasks', () => {
    expect(parentOptions([task('local:1', ['local:2', 'local:3']), task('local:2', [])])).toEqual([
      { key: 'local:1', label: 'local:1 · T local:1 (2)' },
    ]);
  });
});

describe('the parent analysis query', () => {
  it('round-trips through the URL and replaces ids', () => {
    const query = setParent(parseAnalysisQuery(new URLSearchParams('ids=a,b')), 'local:1');
    expect(query.ids).toEqual([]);
    const params = analysisParams(query);
    expect(params.toString()).toBe('parent=local%3A1');
    expect(parseAnalysisQuery(params).parent).toBe('local:1');
  });
  it('drops an unsafe parent', () => {
    expect(parseAnalysisQuery(new URLSearchParams('parent=a%20b')).parent).toBe('');
  });
});

describe('optionsWithSelected', () => {
  const options = [{ key: 'local:1', label: 'one' }];
  it('keeps the options when the value is known or empty', () => {
    expect(optionsWithSelected(options, 'local:1')).toEqual(options);
    expect(optionsWithSelected(options, '')).toEqual(options);
  });
  it('adds an unknown value labelled with its key', () => {
    expect(optionsWithSelected(options, 'local:9')).toEqual([...options, { key: 'local:9', label: 'local:9' }]);
  });
});
