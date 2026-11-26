import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { prefersReducedMotion } from '../../pages/now/chatMode';
import { NowChat } from './NowChat';

const controller = { messages: [{ role: 'user', content: 'hi' }], phase: 'idle', draft: null } as unknown as TaskComposerController;

describe('NowChat without matchMedia', () => {
  it('renders and reports no reduced-motion preference', () => {
    expect(typeof window === 'undefined' || typeof window.matchMedia !== 'function').toBe(true);
    expect(prefersReducedMotion()).toBe(false);
    expect(renderToStaticMarkup(<NowChat controller={controller} agentLabel="Fluid Agent" />)).toContain('aria-live');
  });
});
