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
    expect(getStartedSteps(null, settings(true), 0)).toBeNull();
    expect(showGetStarted(getStartedSteps(now({}), null, 0))).toBe(false);
  });
  it('starts on connecting an agent', () => {
    const steps = getStartedSteps(now({}), settings(false), 0);
    expect(showGetStarted(steps)).toBe(true);
    expect(currentStep(steps!)).toBe('agent');
  });
  it('moves to the first task, then to start work', () => {
    expect(currentStep(getStartedSteps(now({}), settings(true), 0)!)).toBe('task');
    const next = { key: 'a' } as Now['nextTask'];
    expect(currentStep(getStartedSteps(now({ nextTask: next }), settings(true), 0)!)).toBe('work');
  });
  it('disappears once work runs', () => {
    const task = { key: 'a' } as Now['currentTask'];
    expect(showGetStarted(getStartedSteps(now({ currentTask: task }), settings(true), 0))).toBe(false);
  });
  it('stays hidden when idle after earlier agent sessions', () => {
    expect(showGetStarted(getStartedSteps(now({}), settings(true), 2))).toBe(false);
  });
});
