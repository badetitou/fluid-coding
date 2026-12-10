export interface WorkspaceFile {
  path: string;
  source: string;
}

export function upsertFile(files: WorkspaceFile[], file: WorkspaceFile): WorkspaceFile[] {
  const index = files.findIndex((item) => item.path === file.path);
  if (index < 0) return [...files, file];
  return files.map((item, position) => (position === index ? file : item));
}
