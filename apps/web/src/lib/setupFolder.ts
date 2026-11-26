import type { SetupProposal } from '@fluid-coding/contracts';

/** What the one-field create flow shows under the folder field. */
export type FolderPhase =
  | { kind: 'idle' }
  | { kind: 'detecting' }
  | { kind: 'detected'; name: string; repoCount: number; languages: string[] }
  | { kind: 'notFound'; message: string }
  | { kind: 'failed'; message: string };

export interface FolderInput {
  /** Current content of the field. */
  folder: string;
  /** The folder last sent to detection, or null before the first run. */
  checked: string | null;
  busy: boolean;
  error: string | null;
  proposal: SetupProposal | null;
}

export const notFoundMessage = "We can't find that folder.";

const notFoundPattern = /not found|no such|does not exist|doesn't exist|cannot find|can't find|not a directory|not a safe local path/i;

/**
 * Trims, strips matching quotes and converts file:// URIs (keeping Windows drive letters).
 * The server decides what is valid; the UI only cleans what paste and drop bring in.
 */
export function normalizeFolder(folder: string): string {
  let value = folder.trim();
  const quoted = value.match(/^(["'])(.*)\1$/);
  if (quoted) value = (quoted[2] ?? '').trim();
  if (!value.startsWith('file://')) return value;
  const rest = value.slice('file://'.length);
  const drive = rest.match(/^\/?([A-Za-z]:[\\/].*)$/);
  const path = drive ? (drive[1] ?? '') : rest.replace(/^[^/]*/, '');
  try {
    return decodeURIComponent(path);
  } catch {
    return '';
  }
}

/** Last path segment, used as the default project name; never blank. */
export function folderNameFromPath(folder: string): string {
  const parts = normalizeFolder(folder).split(/[\\/]+/).filter(Boolean);
  return parts.at(-1) ?? 'project';
}

/** Splits a server error into "folder is missing" and "anything else" without hiding the latter. */
export function classifyDetectError(message: string): 'notFound' | 'failed' {
  return notFoundPattern.test(message) ? 'notFound' : 'failed';
}

export function proposalLanguages(proposal: SetupProposal): string[] {
  return [...new Set(proposal.repos.flatMap((repo) => repo.languages))].sort();
}

/** Single source of truth for the folder field, the alert and the confirmation card. */
export function deriveFolderPhase(input: FolderInput): FolderPhase {
  const current = normalizeFolder(input.folder);
  if (input.busy) return { kind: 'detecting' };
  if (!current || input.checked !== current) return { kind: 'idle' };
  if (input.error) {
    return classifyDetectError(input.error) === 'notFound'
      ? { kind: 'notFound', message: notFoundMessage }
      : { kind: 'failed', message: input.error };
  }
  if (!input.proposal) return { kind: 'idle' };
  return {
    kind: 'detected',
    name: input.proposal.project.name,
    repoCount: input.proposal.repos.length,
    languages: proposalLanguages(input.proposal),
  };
}

export function canCreate(phase: FolderPhase, missingPermissionCount: number, applying: boolean): boolean {
  return phase.kind === 'detected' && missingPermissionCount === 0 && !applying;
}

/** Path from dropped text: accepts a plain path or a file:// URI, first line only. */
export function pathFromDrop(text: string): string {
  const first = text.split(/\r?\n/).find((line) => line.trim() && !line.startsWith('#')) ?? '';
  return normalizeFolder(first);
}

export function repoCountLabel(count: number): string {
  return count === 1 ? '1 repository' : `${count} repositories`;
}
