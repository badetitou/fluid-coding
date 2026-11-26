export const miller = {
  packages: [
    { name: 'src/tags', count: 4 },
    { name: 'src/codegraph', count: 4 },
    { name: 'src/review', count: 3 },
    { name: 'src/agents', count: 3 },
    { name: 'src/workspace', count: 3 },
  ],
  classes: [
    { name: 'TagStore', tags: ['core', 'tags'] },
    { name: 'Taxonomy', tags: ['core', 'tags'] },
    { name: 'TagProposalService', tags: ['core', 'tags'] },
    { name: 'OrphanDetector', tags: ['core', 'tags', 'new'] },
  ],
  methods: [
    { name: 'applyTag', tags: ['core'] },
    { name: 'findOrphans', tags: ['core', 'new'] },
    { name: 'loadTaxonomy', tags: ['core'] },
  ],
  code: [
    { n: 1, text: "import { tagAssignmentSchema } from '@fluid-coding/contracts';" },
    { n: 2, text: "import type { TagAssignment } from '@fluid-coding/contracts';" },
    { n: 3, text: '' },
    { n: 4, text: 'export function applyTag(input: unknown): TagAssignment {' },
    { n: 5, text: '  const tag = tagAssignmentSchema.parse(input);' },
    { n: 6, text: "  if (!tag.target.key) throw new Error('A tag needs a stable key');" },
    { n: 7, text: "  if (tag.status === 'rejected') return tag;" },
    { n: 8, text: "  return { ...tag, status: 'accepted' };" },
    { n: 9, text: '}' },
  ],
};
