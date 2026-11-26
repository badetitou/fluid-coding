import { describe, expect, it } from 'vitest';
import type { HealthSnapshot } from '../app/health';
import { dotClass, serviceLabel, shouldClosePanel, sourceLabel, statusFacts, warningLabel } from './statusModel';

const health: HealthSnapshot = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0',
  contract: 1,
  dataSource: 'real',
  generation: 'real:atlas',
  projectId: 'atlas',
  projectCount: 3,
  warnings: ['git not found'],
  symbols: 128,
  cells: 12,
  layers: 4,
  domains: 3,
  tags: 17,
  tasks: 5,
  changedFileCount: 2,
};

describe('status bar model', () => {
  it('derives server labels and counts from the health response', () => {
    expect(dotClass(health)).toBe('is-online');
    expect(dotClass(null)).toBe('is-offline');
    expect(serviceLabel(health, 'server')).toBe('fluid-server · ok');
    expect(serviceLabel(null, 'mock')).toBe('no server · local demo');
    expect(sourceLabel('real', 'server')).toBe('real project');
    expect(sourceLabel('demo', 'server')).toBe('demo project');
    expect(sourceLabel('mock', 'mock')).toBe('local demo');
    expect(warningLabel(1)).toBe('index warning · 1');
    expect(warningLabel(3)).toBe('index warnings · 3');
  });

  it('closes the open status panel only for clicks outside it', () => {
    expect(shouldClosePanel(true, false)).toBe(true);
    expect(shouldClosePanel(true, true)).toBe(false);
    expect(shouldClosePanel(false, false)).toBe(false);
  });

  it('lists only facts the server actually reported', () => {
    const facts = statusFacts({ health, generation: 'real:atlas', source: 'real', mode: 'server' });
    const values = Object.fromEntries(facts.map((fact) => [fact.label, fact.value]));

    expect(values).toMatchObject({
      Service: 'fluid-server v0.1.0',
      Contract: '1',
      Project: 'atlas',
      Symbols: '128',
      Cells: '12',
      Tasks: '5',
      'Changed files': '2',
    });
    expect(facts.some((fact) => fact.value.includes('150 KB'))).toBe(false);
  });

  it('never invents server counts in local demo mode', () => {
    const facts = statusFacts({ health: null, generation: 'g-0128', source: 'mock', mode: 'mock' });
    const values = Object.fromEntries(facts.map((fact) => [fact.label, fact.value]));

    expect(values).toEqual({
      Mode: 'local demo',
      Source: 'local demo',
      Generation: 'g-0128',
      Data: 'demo fixtures, no server connected',
    });
  });
});
