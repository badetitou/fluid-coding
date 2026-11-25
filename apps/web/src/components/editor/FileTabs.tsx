import { fileName } from '../../lib/editor';
import type { WorkspaceFile } from '../../lib/patches';

interface FileTabsProps {
  files: WorkspaceFile[];
  activePath: string;
  onSelect(path: string): void;
}

export function FileTabs({ files, activePath, onSelect }: FileTabsProps) {
  return (
    <nav className="editor-tabs" aria-label="Open files">
      {files.map((file) => (
        <button
          key={file.path}
          type="button"
          className="editor-tab"
          data-active={file.path === activePath}
          onClick={() => onSelect(file.path)}
          title={file.path}
        >
          <span className="editor-tab-name">{fileName(file.path)}</span>
          <span className="editor-tab-dir">{file.path.split('/').slice(0, -1).join('/')}</span>
        </button>
      ))}
    </nav>
  );
}
