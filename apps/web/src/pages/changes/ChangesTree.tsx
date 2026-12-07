import type { KeyboardEvent } from 'react';
import type { FileTreeNode } from '../../mock/data';
import { folderProgress, statusLetter, statusOf, treeFocusAfterKey, visibleTreeRows, type ProgressMap } from './model';
import { ProgressTag, ViewedCheck } from './ViewedCheck';
import { Icon } from '../../components/Icon';

interface ChangesTreeProps {
  nodes: FileTreeNode[];
  collapsed: ReadonlySet<string>;
  selectedPath: string;
  onToggle(path: string): void;
  onSelect(path: string): void;
  statuses: ProgressMap;
  onMark(path: string): void;
}

const arrows = ['ArrowDown', 'ArrowUp', 'ArrowRight', 'ArrowLeft'] as const;

/** Renders the rows already shaped by `fluid-core`; expand/collapse is the only local state. */
export function ChangesTree({
  nodes,
  collapsed,
  selectedPath,
  onToggle,
  onSelect,
  statuses,
  onMark,
}: ChangesTreeProps) {
  const rows = visibleTreeRows(nodes, collapsed);
  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    const key = arrows.find((candidate) => candidate === event.key);
    if (!key) return;
    const source = (event.target as HTMLElement).closest<HTMLButtonElement>('.tree-row');
    const path = source?.dataset.path;
    if (!path) return;
    event.preventDefault();
    const move = treeFocusAfterKey(rows, path, key, collapsed);
    if (!move) return;
    if (move.toggle) onToggle(move.toggle);
    const buttons = event.currentTarget.querySelectorAll<HTMLButtonElement>('.tree-row');
    Array.from(buttons)
      .find((button) => button.dataset.path === move.path)
      ?.focus();
  };

  return (
    <ul className="file-list tree-list" role="tree" aria-label="Changed files" onKeyDown={onKeyDown}>
      {rows.map((row) => {
        const { node, depth, hasChildren, collapsed: isCollapsed } = row;
        const label = hasChildren ? `${node.label} ${node.files} changed files` : node.label;
        const status = statusOf(statuses, node.path);
        const roll = hasChildren ? folderProgress(node, statuses) : null;
        return (
          <li key={node.path} role="none" className="file-row" data-progress={hasChildren ? undefined : status}>
            {hasChildren ? (
              <span className="viewed-check" aria-hidden="true" />
            ) : (
              <ViewedCheck path={node.path} status={status} onToggle={onMark} />
            )}
            <button
              type="button"
              role="treeitem"
              data-path={node.path}
              className={`file-item tree-row${hasChildren ? ' is-folder' : ''}`}
              style={{ paddingLeft: 12 + depth * 14 }}
              aria-level={depth + 1}
              aria-expanded={hasChildren ? !isCollapsed : undefined}
              aria-selected={node.kind === 'file' && node.path === selectedPath ? true : undefined}
              aria-label={hasChildren ? `${label}, ${isCollapsed ? 'collapsed' : 'expanded'}` : label}
              title={node.path}
              onClick={() => (hasChildren ? onToggle(node.path) : onSelect(node.path))}
            >
              <span className="tree-caret" aria-hidden="true">
                {hasChildren ? <Icon name={isCollapsed ? 'chevron-right' : 'chevron-down'} size={12} /> : null}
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
              {roll ? <span className="progress-tag">{roll.done}/{roll.total}</span> : <ProgressTag status={status} />}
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
