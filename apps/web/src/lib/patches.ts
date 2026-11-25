import {
  patchProposalSchema,
  type PatchHunk,
  type PatchProposal,
} from '@fluid-coding/contracts';

/** Both agent and edit schemas share these fields; only optional fields differ. */
export interface ApplicableFilePatch {
  path: string;
  hunks: PatchHunk[];
  after?: string | null;
}

export interface ApplicablePatch {
  id: string;
  taskKey: string;
  summary: string;
  files: ApplicableFilePatch[];
  baseCheckpoint?: string | null;
}

export interface WorkspaceFile {
  path: string;
  source: string;
}

export type HunkRowKind = 'hunk' | 'del' | 'add';

export interface HunkRow {
  key: string;
  kind: HunkRowKind;
  oldLine?: number;
  newLine?: number;
  text: string;
}

/** Validate an untrusted patch proposal from the agent/edit HTTP surface. */
export function parsePatchProposal(value: unknown): PatchProposal {
  return patchProposalSchema.parse(value);
}

/** Flatten one file patch into display rows without touching the DOM. */
export function hunkRows(file: ApplicableFilePatch): HunkRow[] {
  const rows: HunkRow[] = [];
  file.hunks.forEach((hunk, hunkIndex) => {
    rows.push({
      key: `h-${hunkIndex}`,
      kind: 'hunk',
      text: `@@ -${hunk.oldStart},${hunk.oldLines.length} +${hunk.oldStart},${hunk.newLines.length} @@`,
    });
    const length = Math.max(hunk.oldLines.length, hunk.newLines.length);
    for (let offset = 0; offset < length; offset += 1) {
      const oldLine = hunk.oldLines[offset];
      const newLine = hunk.newLines[offset];
      if (oldLine !== undefined) {
        rows.push({
          key: `h-${hunkIndex}-o-${offset}`,
          kind: 'del',
          oldLine: hunk.oldStart + offset,
          text: oldLine,
        });
      }
      if (newLine !== undefined) {
        rows.push({
          key: `h-${hunkIndex}-n-${offset}`,
          kind: 'add',
          newLine: hunk.oldStart + offset,
          text: newLine,
        });
      }
    }
  });
  return rows;
}

/** Apply hunks from the bottom up so earlier positions stay valid. */
export function applyHunksToSource(source: string, hunks: PatchHunk[]): string {
  const lines = source.length > 0 ? source.split('\n') : [];
  [...hunks]
    .sort((left, right) => right.oldStart - left.oldStart)
    .forEach((hunk) => {
      const start = Math.max(0, hunk.oldStart - 1);
      lines.splice(start, hunk.oldLines.length, ...hunk.newLines);
    });
  return lines.join('\n');
}

export function applyPatchToFile(file: WorkspaceFile, patch: ApplicableFilePatch): string {
  return patch.after ?? applyHunksToSource(file.source, patch.hunks);
}

/** Mirror an accepted patch into the local editor workspace. */
export function applyPatchToFiles(files: WorkspaceFile[], patch: ApplicablePatch): WorkspaceFile[] {
  const result = [...files];
  patch.files.forEach((filePatch) => {
    const index = result.findIndex((file) => file.path === filePatch.path);
    if (index >= 0) {
      const existing = result[index];
      if (existing) result[index] = { ...existing, source: applyPatchToFile(existing, filePatch) };
      return;
    }
    result.push({ path: filePatch.path, source: applyPatchToFile({ path: filePatch.path, source: '' }, filePatch) });
  });
  return result;
}

export function upsertFile(files: WorkspaceFile[], file: WorkspaceFile): WorkspaceFile[] {
  const index = files.findIndex((item) => item.path === file.path);
  if (index < 0) return [...files, file];
  return files.map((item, position) => (position === index ? file : item));
}
