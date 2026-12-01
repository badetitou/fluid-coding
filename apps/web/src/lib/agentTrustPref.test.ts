import { describe, expect, it, vi } from 'vitest';
import {
  AGENT_TRUST_KEY,
  DEFAULT_AGENT_TRUST,
  readAgentTrust,
  writeAgentTrust,
  type TrustStorage,
} from './agentTrustPref';

function memoryStorage(): TrustStorage & { values: Map<string, string> } {
  const values = new Map<string, string>();
  return {
    values,
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      values.set(key, value);
    },
  };
}

const throwingStorage: TrustStorage = {
  getItem: () => {
    throw new Error('denied');
  },
  setItem: () => {
    throw new Error('denied');
  },
};

describe('agentTrustPref', () => {
  it('defaults to auto', () => {
    expect(DEFAULT_AGENT_TRUST).toBe('auto');
    expect(readAgentTrust(memoryStorage())).toBe('auto');
  });

  it('restores the mode the viewer last chose', () => {
    const storage = memoryStorage();
    writeAgentTrust(storage, 'task');
    expect(storage.values.get(AGENT_TRUST_KEY)).toBe('task');
    expect(readAgentTrust(storage)).toBe('task');
  });

  it('ignores a stored value that is not a known mode', () => {
    const storage = memoryStorage();
    storage.values.set(AGENT_TRUST_KEY, 'yolo');
    expect(readAgentTrust(storage)).toBe('auto');
  });

  it('falls back to auto without storage or when storage throws', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    expect(readAgentTrust(null)).toBe('auto');
    expect(readAgentTrust(throwingStorage)).toBe('auto');
    expect(() => writeAgentTrust(throwingStorage, 'ask')).not.toThrow();
    expect(() => writeAgentTrust(undefined, 'ask')).not.toThrow();
    warn.mockRestore();
  });
});
