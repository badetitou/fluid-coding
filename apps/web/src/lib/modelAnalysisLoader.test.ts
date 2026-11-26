import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it, vi } from 'vitest';
import { createModelAnalysisLoader } from './modelAnalysisLoader';

const payload: unknown = JSON.parse(
  readFileSync(
    resolve(dirname(fileURLToPath(import.meta.url)), '../../../../fixtures/contracts/model-analysis.json'),
    'utf8',
  ),
);
const settle = () => new Promise((done) => setTimeout(done, 0));

describe('model analysis loader', () => {
  it('goes idle -> loading -> ready with the parsed payload and notifies subscribers', async () => {
    const fetchJson = vi.fn(() => Promise.resolve(payload));
    const loader = createModelAnalysisLoader(fetchJson);
    const seen: string[] = [];
    loader.subscribe(() => seen.push(loader.getState().status));

    expect(loader.getState().status).toBe('idle');
    loader.start();
    expect(loader.getState().status).toBe('loading');
    await settle();

    const state = loader.getState();
    expect(state.status).toBe('ready');
    if (state.status === 'ready') {
      expect(state.analysis.cycles).toHaveLength(1);
      expect(state.analysis.baseline.source).toBe('head');
      expect(state.analysis.delta?.isolated).toBe(1);
    }
    expect(seen).toEqual(['loading', 'ready']);
  });

  it('fetches only once, even when started again while loading or after success', async () => {
    const fetchJson = vi.fn(() => Promise.resolve(payload));
    const loader = createModelAnalysisLoader(fetchJson);
    loader.start();
    loader.start();
    await settle();
    loader.start();
    expect(fetchJson).toHaveBeenCalledTimes(1);
  });

  it('turns a rejected fetch into an error state', async () => {
    const loader = createModelAnalysisLoader(() => Promise.reject(new Error('503 busy')));
    loader.start();
    await settle();
    expect(loader.getState()).toEqual({ status: 'error', message: '503 busy' });
  });

  it('turns an invalid payload into an error state instead of throwing', async () => {
    const loader = createModelAnalysisLoader(() => Promise.resolve({ cycles: 'nope' }));
    loader.start();
    await settle();
    const state = loader.getState();
    expect(state.status).toBe('error');
    if (state.status === 'error') expect(state.message).toContain('Unexpected analysis payload');
  });

  it('stops notifying after unsubscribe', async () => {
    const loader = createModelAnalysisLoader(() => Promise.resolve(payload));
    const listener = vi.fn();
    const off = loader.subscribe(listener);
    off();
    loader.start();
    await settle();
    expect(listener).not.toHaveBeenCalled();
  });
});
