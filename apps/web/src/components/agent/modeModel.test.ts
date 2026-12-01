import { describe, expect, it } from 'vitest';
import {
  DEFAULT_DOCK_MODE,
  DOCK_MODES,
  dockModeFromTrust,
  isIntakeMode,
  modeForConversation,
  modeHint,
  modeOnProjectLoad,
  trustLabel,
  trustOfMode,
} from './modeModel';

describe('dock modes', () => {
  it('offers auto, Ask and Create a task, in that order', () => {
    expect(DOCK_MODES.map((mode) => mode.label)).toEqual(['auto', 'Ask', 'Create a task']);
  });

  it('opens on Create a task when the project sets nothing', () => {
    expect(DEFAULT_DOCK_MODE).toBe('task');
  });

  it('reads the project default trust as a mode, both ways', () => {
    expect(dockModeFromTrust('propose')).toBe('task');
    expect(dockModeFromTrust('edit')).toBe('ask');
    expect(dockModeFromTrust('auto')).toBe('auto');
    for (const { id } of DOCK_MODES) expect(dockModeFromTrust(trustOfMode(id))).toBe(id);
  });

  it('keeps the run trust on the mode: Create a task never applies a patch', () => {
    expect(trustOfMode('task')).toBe('propose');
    expect(trustOfMode('ask')).toBe('edit');
    expect(trustOfMode('auto')).toBe('auto');
  });

  it('applies the project default only when no mode was chosen while it loaded', () => {
    expect(modeOnProjectLoad(false, 'auto')).toBe('auto');
    expect(modeOnProjectLoad(false, 'propose')).toBe('task');
    expect(modeOnProjectLoad(true, 'auto')).toBeNull();
  });

  it('shows the intake only for Create a task', () => {
    expect(DOCK_MODES.filter((mode) => isIntakeMode(mode.id)).map((mode) => mode.id)).toEqual(['task']);
  });

  it('labels stored trust values with the dock names', () => {
    expect(trustLabel('propose')).toBe('Create a task');
    expect(trustLabel('edit')).toBe('Ask');
    expect(trustLabel('auto')).toBe('auto');
  });

  it('shows a conversation in the agent chat, keeping Ask or auto as chosen', () => {
    expect(modeForConversation('task')).toBe('ask');
    expect(modeForConversation('ask')).toBe('ask');
    expect(modeForConversation('auto')).toBe('auto');
  });

  it('says what Send does in each mode', () => {
    expect(modeHint('task', 'fluid')).toContain('Nothing is created until you confirm');
    expect(modeHint('task', 'fluid')).toContain('fluid');
    expect(modeHint('ask', 'fluid')).toContain('asks before it changes code');
    expect(modeHint('auto', 'fluid')).toContain('without asking');
  });
});
