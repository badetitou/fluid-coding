import { describe, expect, it } from 'vitest';
import { taskChecksSignature } from './useTaskChecks';

describe('taskChecksSignature', () => {
  it('is one identity for the visible key set, not one per card render', () => {
    const keys = ['github:o/r#1', 'github:o/r#2'];
    expect(taskChecksSignature([...keys])).toBe(taskChecksSignature(keys));
    expect(taskChecksSignature([...keys, 'github:o/r#3'])).not.toBe(taskChecksSignature(keys));
    expect(taskChecksSignature([])).toBe('');
  });
});
