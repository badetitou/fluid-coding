import type { FileTreeNode } from '../../mock/data';
import { statusLetter, visibleTreeRows } from './model';

interface ChangesTreeProps {
  nodes: FileTreeNode[];
  collapsed: ReadonlySet<string>;
  selectedPath: string;
  onToggle(path: string): void;
  onSelect(path: string): void;
}

/** Renders the rows already shaped by `fluid-core`; expand/collapse is the only local state. */
export function ChangesTree({
  nodes,
  collapsed,
  selectedPath,
  onToggle,
  onSelect,
}: ChangesTreeProps) {
  const rows = visibleTreeRows(nodes, collapsed);
  return (
    <ul className="file-list tree-list">
      {rows.map((row) => {
        const { node, depth, hasChildren, collapsed: isCollapsed } = row;
        return (
          <li key={node.path}>
            <button
              type="button"
              className={`file-item tree-row${hasChildren ? ' is-folder' : ''}`}
              style={{ paddingLeft: 12 + depth * 14 }}
              aria-current={node.kind === 'file' && node.path === selectedPath ? 'true' : undefined}
              aria-expanded={hasChildren ? !isCollapsed : undefined}
              title={node.path}
              onClick={() => (hasChildren ? onToggle(node.path) : onSelect(node.path))}
            >
              <span className="tree-caret" aria-hidden="true">
                {hasChildren ? (isCollapsed ? '▸' : '▾') : ''}
              </span>
              {node.status ? (
                <span className={`file-status is-${node.status}`} aria-hidden="true">
                  {statusLetter[node.status]}
                </span>
              ) : (
                <span className="file-status is-folder" aria-hidden="true">
                  {node.files}
                </span>
              )}
              <span className="tree-label">{node.label}</span>
              <span className="file-stats">
                <span className="diff-add">+{node.additions}</span>
                <span className="diff-del">−{node.deletions}</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
