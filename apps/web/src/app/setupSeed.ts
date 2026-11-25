import type { DetectedWorkspace, SetupGuidedInput, SetupRepoInput } from '@fluid-coding/contracts';

/**
 * Seeds the guided form from filesystem facts exactly once.
 * A user edit (or a second status fetch) always wins over detection.
 */
export function seedGuidedFromDetection(
  guided: SetupGuidedInput,
  detected: DetectedWorkspace | null,
  options: { seeded: boolean; dirty: boolean },
): { guided: SetupGuidedInput; seeded: boolean } {
  if (options.seeded || options.dirty || !detected) {
    return { guided, seeded: options.seeded };
  }
  return {
    guided: {
      ...guided,
      name: detected.name || guided.name,
      root: detected.root,
      repos: detectedRepos(detected),
    },
    seeded: true,
  };
}

function detectedRepos(detected: DetectedWorkspace): SetupRepoInput[] {
  const fallback = detected.name || 'project';
  return detected.repoPaths.map((path) => ({
    repoKey: path === '.' ? fallback : path.split('/').filter(Boolean).at(-1) || fallback,
    path,
  }));
}
