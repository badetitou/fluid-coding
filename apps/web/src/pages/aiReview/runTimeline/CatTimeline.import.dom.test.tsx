// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CatDataset } from '@fluid-coding/contracts';
import { CatTimeline } from './CatTimeline';

vi.mock('@evref-bl/coding-agent-timeline/viewer', () => {
  throw new Error('chunk lost');
});

afterEach(cleanup);

describe('CatTimeline when the viewer chunk fails to load', () => {
  it('says so in an alert and does not crash', async () => {
    render(<CatTimeline dataset={{ v: 2, t0: 0, calls: [] } as unknown as CatDataset} />);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('could not be loaded');
  });
});
