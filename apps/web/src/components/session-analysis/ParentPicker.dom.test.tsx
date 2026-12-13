// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { api } from '../../api/tasks';
import { ParentPicker } from './ParentPicker';

vi.mock('../../api/tasks', () => ({ api: { tasks: vi.fn() } }));

afterEach(() => {
  cleanup();
  vi.mocked(api.tasks).mockReset();
});

const parent = { key: 'P-1', title: 'Parent', children: ['C-1'] };

describe('ParentPicker in a DOM', () => {
  it('shows the selected parent even when the list does not hold it', async () => {
    vi.mocked(api.tasks).mockResolvedValue([parent] as never);
    render(<ParentPicker value="GONE-9" onChange={() => undefined} />);
    expect(await screen.findByRole('option', { name: 'P-1 · Parent (1)' })).toBeTruthy();
    expect(screen.getByRole('option', { name: 'GONE-9' })).toBeTruthy();
  });

  it('says the tickets are unavailable when the list fails', async () => {
    vi.mocked(api.tasks).mockRejectedValue(new Error('down'));
    render(<ParentPicker value="" onChange={() => undefined} />);
    expect(await screen.findByText('Parent tickets unavailable')).toBeTruthy();
  });

  it('calls the change handler with the chosen parent key', async () => {
    vi.mocked(api.tasks).mockResolvedValue([parent] as never);
    const onChange = vi.fn();
    render(<ParentPicker value="" onChange={onChange} />);
    await screen.findByRole('option', { name: 'P-1 · Parent (1)' });
    fireEvent.change(screen.getByRole('combobox', { name: 'Parent ticket' }), { target: { value: 'P-1' } });
    expect(onChange).toHaveBeenCalledWith('P-1');
  });
});
