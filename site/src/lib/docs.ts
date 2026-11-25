import type { AstroComponentFactory } from 'astro/runtime/server/index.js';

interface MarkdownModule {
  default: AstroComponentFactory;
  frontmatter: { title?: string; description?: string };
}

export interface DocEntry {
  slug: string;
  Content: AstroComponentFactory;
  frontmatter: { title?: string; description?: string };
  sourcePath: string;
}

function sourcePathOf(filePath: string): string {
  return filePath.match(/content\/docs\/(.*)\.md$/)?.[1] ?? '';
}

// README.md is the index of its folder, so its route is the folder itself.
function slugOf(sourcePath: string): string {
  return sourcePath === 'README' || sourcePath.endsWith('/README')
    ? sourcePath.slice(0, -'README'.length)
    : sourcePath;
}

export function loadDocs(): DocEntry[] {
  const modules = import.meta.glob<MarkdownModule>('../content/docs/**/*.md', { eager: true });
  return Object.entries(modules).map(([filePath, module]) => {
    const sourcePath = sourcePathOf(filePath);
    return {
      slug: slugOf(sourcePath),
      Content: module.default,
      frontmatter: module.frontmatter,
      sourcePath,
    };
  });
}
