import { describe, expect, it } from 'vitest';
import {
  checkStatusLabel,
  checkStatusTone,
  checksLabel,
  checksTone,
  requestStateLabel,
  requestStateTone,
} from './taskPullRequests';

describe('task pull request labels', () => {
  it('names an absent check run explicitly instead of calling it a pass', () => {
    expect(checksLabel('none')).toBe('No checks');
    expect(checksTone('none')).toBe('muted');
    expect(checksLabel('success')).toBe('Checks passed');
    expect(checksTone('failure')).toBe('bad');
    expect(checksTone('pending')).toBe('pending');
  });

  it('maps each check status to a label and a tone', () => {
    expect(checkStatusLabel('pending')).toBe('running');
    expect(checkStatusTone('passed')).toBe('good');
    expect(checkStatusTone('failed')).toBe('bad');
    expect(checkStatusTone('unknown')).toBe('muted');
  });

  it('shows a draft as draft and keeps merged and closed as the forge reports them', () => {
    expect(requestStateLabel({ state: 'open', draft: true })).toBe('Draft');
    expect(requestStateLabel({ state: 'open', draft: false })).toBe('Open');
    expect(requestStateLabel({ state: 'merged', draft: false })).toBe('Merged');
    expect(requestStateLabel({ state: 'closed', draft: false })).toBe('Closed');
    expect(requestStateTone({ state: 'closed', draft: false })).toBe('muted');
  });
});
