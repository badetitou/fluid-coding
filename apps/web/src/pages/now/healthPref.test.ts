import { describe, expect, it, vi } from 'vitest';
import { HEALTH_OPEN_KEY, readOpen, writeOpen, type HealthStorage } from './healthPref';

function memoryStorage(): HealthStorage & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      values.set(key, value);
    },
  };
}

const throwingStorage: HealthStorage = {
  getItem: () => {
    throw new Error('denied');
  },
  setItem: () => {
    throw new Error('denied');
  },
};

describe('healthPref', () => {
  it('uses the documented key', () => {
    expect(HEALTH_OPEN_KEY).toBe('fluid.now.modelHealth.open');
  });

  it('defaults to closed when nothing is stored', () => {
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    expect(readOpen(memoryStorage())).toBe(false);
  });

  it('round-trips the open state as "1" and "0"', () => {
    const storage = memoryStorage();
    writeOpen(storage, true);
    expect(storage.values.get(HEALTH_OPEN_KEY)).toBe('1');
    expect(readOpen(storage)).toBe(true);
    writeOpen(storage, false);
    expect(storage.values.get(HEALTH_OPEN_KEY)).toBe('0');
    expect(readOpen(storage)).toBe(false);
  });

  it('treats any stored value other than "1" as closed', () => {
    const storage = memoryStorage();
    storage.values.set(HEALTH_OPEN_KEY, 'true');
    expect(readOpen(storage)).toBe(false);
  });

  it('does not throw when storage throws, and reads as closed', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    expect(readOpen(throwingStorage)).toBe(false);
    expect(() => writeOpen(throwingStorage, true)).not.toThrow();
    expect(warn).toHaveBeenCalledTimes(2);
    warn.mockRestore();
  });

  it('is a no-op when storage is null or missing', () => {
    expect(readOpen(null)).toBe(false);
    expect(readOpen(undefined)).toBe(false);
    expect(() => writeOpen(null, true)).not.toThrow();
    expect(() => writeOpen(undefined, false)).not.toThrow();
  });
});
