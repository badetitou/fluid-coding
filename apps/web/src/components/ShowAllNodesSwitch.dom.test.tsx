// @vitest-environment jsdom
import { useState } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ShowAllNodesSwitch } from './ShowAllNodesSwitch';

afterEach(cleanup);

/** Mirrors the page: a save that throws becomes the error shown beside the switch. */
function Harness({ save }: { save: (next: boolean) => void }) {
  const [error, setError] = useState<string | null>(null);
  const onChange = (next: boolean) => {
    try {
      save(next);
      setError(null);
    } catch (e) {
      setError((e as Error).message);
    }
  };
  return <ShowAllNodesSwitch checked={false} disabled={false} error={error} onChange={onChange} />;
}

describe('ShowAllNodesSwitch in a DOM', () => {
  it('is labelled and a click calls the handler once with the next value', () => {
    const save = vi.fn();
    render(<Harness save={save} />);
    fireEvent.click(screen.getByRole('switch', { name: 'Show all nodes' }));
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith(true);
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('shows a failing save in a role=alert element', () => {
    render(<Harness save={() => { throw new Error('PUT failed'); }} />);
    fireEvent.click(screen.getByRole('switch', { name: 'Show all nodes' }));
    expect(screen.getByRole('alert').textContent).toBe('PUT failed');
  });
});
