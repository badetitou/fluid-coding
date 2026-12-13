// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { Task } from '@fluid-coding/contracts';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { OrchestrationSwitch } from './OrchestrationSwitch';

afterEach(cleanup);

const task = { key: 'T-1', orchestration: 'off' } as unknown as Task;
const NAME = 'Run sub-tasks one by one';

describe('OrchestrationSwitch in a DOM', () => {
  it('is labelled and a click saves the toggled value once', async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(<OrchestrationSwitch task={task} onSave={onSave} />);
    fireEvent.click(screen.getByRole('switch', { name: NAME }));
    await waitFor(() => expect(screen.queryByText('Saving…')).toBeNull());
    expect(onSave).toHaveBeenCalledTimes(1);
    expect(onSave).toHaveBeenCalledWith('T-1', 'stacked');
  });

  it('is disabled while the save is pending', async () => {
    let finish: () => void = () => undefined;
    const onSave = vi.fn(() => new Promise<void>((resolve) => { finish = resolve; }));
    render(<OrchestrationSwitch task={task} onSave={onSave} />);
    fireEvent.click(screen.getByRole('switch', { name: NAME }));
    expect((await screen.findByRole('switch', { name: NAME })).hasAttribute('disabled')).toBe(true);
    finish();
    await waitFor(() => expect(screen.getByRole('switch', { name: NAME }).hasAttribute('disabled')).toBe(false));
  });

  it('shows a failed save in a role=alert and keeps the saved value', async () => {
    const onSave = vi.fn().mockRejectedValue(new Error('boom'));
    render(<OrchestrationSwitch task={task} onSave={onSave} />);
    fireEvent.click(screen.getByRole('switch', { name: NAME }));
    expect((await screen.findByRole('alert')).textContent).toBe('Could not save: boom');
    expect(screen.getByRole('switch', { name: NAME }).getAttribute('aria-checked')).toBe('false');
  });
});
