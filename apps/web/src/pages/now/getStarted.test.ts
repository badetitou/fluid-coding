import { describe, expect, it } from 'vitest';
import type { GeneralSettingsView, Now } from '@fluid-coding/contracts';
import { currentStep, getStartedSteps, showGetStarted } from './getStarted';

const now = (over: Partial<Now>): Now => ({
  currentAgent: null, currentTask: null, nextTask: null,
  toReview: { patches: { count: 0, items: [] } },
  reviewQueue: { proposedTags: { count: 0, items: [] }, inReviewTasks: { count: 0, items: [] } },
  warnings: { count: 0, items: [] }, modelHealth: null, errors: [], ...over,
}) as Now;
const settings = (detected: boolean) =>
  ({ providers: [{ detected }] }) as unknown as GeneralSettingsView;

describe('getStarted', () => {
  it('waits for data', () => {
    expect(getStartedSteps(null, settings(true))).toBeNull();
    expect(showGetStarted(getStartedSteps(now({}), null))).toBe(false);
  });
  it('starts on connecting an agent', () => {
    const steps = getStartedSteps(now({}), settings(false));
    expect(showGetStarted(steps)).toBe(true);
    expect(currentStep(steps!)).toBe('agent');
  });
  it('moves to the first task, then to start work', () => {
    expect(currentStep(getStartedSteps(now({}), settings(true))!)).toBe('task');
    const next = { key: 'a' } as Now['nextTask'];
    expect(currentStep(getStartedSteps(now({ nextTask: next }), settings(true))!)).toBe('work');
  });
  it('disappears once work runs', () => {
    const task = { key: 'a' } as Now['currentTask'];
    expect(showGetStarted(getStartedSteps(now({ currentTask: task }), settings(true)))).toBe(false);
  });
});
