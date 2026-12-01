import { describe, expect, it } from 'vitest';
import { welcomeTitle } from './model';

describe('welcomeTitle', () => {
  it('says welcome back when a project is known', () => {
    expect(welcomeTitle(2)).toBe('Welcome back');
  });

  it('does not say welcome back without a project', () => {
    expect(welcomeTitle(0)).toBe('Welcome to fluid-coding');
  });

  it('does not say welcome back before the status has loaded', () => {
    expect(welcomeTitle(null)).toBe('Welcome to fluid-coding');
  });
});
