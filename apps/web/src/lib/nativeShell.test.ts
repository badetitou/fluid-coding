import { describe, expect, it } from 'vitest';
import { incomingShellPaths, isNativeShell, postShellCommand } from './nativeShell';

describe('native shell bridge', () => {
  it('is absent outside the macOS window', () => {
    expect(isNativeShell()).toBe(false);
    expect(postShellCommand({ kind: 'attach-pick' })).toBe(false);
  });

  it('keeps only the path strings the shell hands back', () => {
    expect(incomingShellPaths(['/a/b.png', '  ', 42, null, '/a/c.pdf'])).toEqual(['/a/b.png', '/a/c.pdf']);
    expect(incomingShellPaths(undefined)).toEqual([]);
    expect(incomingShellPaths({ paths: ['/a'] })).toEqual([]);
  });
});
