import { setupGuidedInputSchema, type DetectedWorkspace } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { seedGuidedFromDetection } from './setupSeed';

const detected: DetectedWorkspace = {
  root: '/dev/my-project',
  name: 'my-project',
  gitRoot: true,
  configured: false,
  source: 'gitRoot',
  repoPaths: ['.', 'apps/web', 'crates/core'],
};

const blank = () => setupGuidedInputSchema.parse({});

describe('setup status seeding', () => {
  it('seeds the name, root and repository rows from detected facts', () => {
    const result = seedGuidedFromDetection(blank(), detected, { seeded: false, dirty: false });
    expect(result.seeded).toBe(true);
    expect(result.guided.name).toBe('my-project');
    expect(result.guided.root).toBe('/dev/my-project');
    expect(result.guided.repos).toEqual([
      { repoKey: 'my-project', path: '.' },
      { repoKey: 'web', path: 'apps/web' },
      { repoKey: 'core', path: 'crates/core' },
    ]);
  });

  it('never overwrites an explicit user edit', () => {
    const edited = { ...blank(), name: 'Chosen name', root: '/manual/path' };
    const result = seedGuidedFromDetection(edited, detected, { seeded: false, dirty: true });
    expect(result).toEqual({ guided: edited, seeded: false });
  });

  it('does not re-seed on a later status update', () => {
    const seeded = seedGuidedFromDetection(blank(), detected, { seeded: false, dirty: false });
    const later = seedGuidedFromDetection(
      { ...seeded.guided, name: 'Renamed' },
      detected,
      { seeded: true, dirty: false },
    );
    expect(later.guided.name).toBe('Renamed');
    expect(later.seeded).toBe(true);
  });

  it('keeps manual entry when detection is unavailable', () => {
    const result = seedGuidedFromDetection(blank(), null, { seeded: false, dirty: false });
    expect(result).toEqual({ guided: blank(), seeded: false });
  });
});
