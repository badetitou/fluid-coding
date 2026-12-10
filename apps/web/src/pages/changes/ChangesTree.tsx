import type { KeyboardEvent } from 'react';
import type { FileTreeNode } from '../../mock/data';
import { folderProgress, statusLetter, statusOf, treeFocusAfterKey, visibleTreeRows, type ProgressMap } from './model';
import { ProgressTag, ViewedCheck } from './ViewedCheck';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { fileItem, fileLabel, fileList, fileRow, fileStats, fileStatus, progressTag } from './rowStyles';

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
    const source = (event.target as HTMLElement).closest<HTMLButtonElement>('[role="treeitem"]');
    const path = source?.dataset.path;
    if (!path) return;
    event.preventDefault();
    const move = treeFocusAfterKey(rows, path, key, collapsed);
    if (!move) return;
    if (move.toggle) onToggle(move.toggle);
    const buttons = event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="treeitem"]');
    Array.from(buttons)
      .find((button) => button.dataset.path === move.path)
      ?.focus();
  };

  return (
    <ul className={fileList} role="tree" aria-label="Changed files" onKeyDown={onKeyDown}>
      {rows.map((row) => {
        const { node, depth, hasChildren, collapsed: isCollapsed } = row;
        const label = hasChildren ? `${node.label} ${node.files} changed files` : node.label;
        const status = statusOf(statuses, node.path);
        const roll = hasChildren ? folderProgress(node, statuses) : null;
        return (
          <li key={node.path} role="none" className={fileRow({ progress: hasChildren ? null : status })} data-progress={hasChildren ? undefined : status}>
            {hasChildren ? (
              <span className="min-h-8" aria-hidden="true" />
            ) : (
              <ViewedCheck path={node.path} status={status} onToggle={onMark} />
            )}
            <button
              type="button"
              role="treeitem"
              data-path={node.path}
              className={fileItem({ layout: 'tree' })}
              style={{ paddingLeft: 12 + depth * 14 }}
              aria-level={depth + 1}
              aria-expanded={hasChildren ? !isCollapsed : undefined}
              aria-selected={node.kind === 'file' && node.path === selectedPath ? true : undefined}
              aria-label={hasChildren ? `${label}, ${isCollapsed ? 'collapsed' : 'expanded'}` : label}
              title={node.path}
              onClick={() => (hasChildren ? onToggle(node.path) : onSelect(node.path))}
            >
              <span className="text-muted-foreground" aria-hidden="true">
                {hasChildren ? (isCollapsed ? <ChevronRight className="size-3" /> : <ChevronDown className="size-3" />) : null}
              </span>
              {node.status ? (
                <span className={fileStatus({ kind: node.status })} aria-hidden="true">
                  {statusLetter[node.status]}
                </span>
              ) : (
                <span className={fileStatus({ kind: 'folder' })} aria-hidden="true">
                  {node.files}
                </span>
              )}
              <span className={cn(fileLabel, hasChildren ? 'font-semibold text-(--ink-2)' : status === 'viewed' && 'text-muted-foreground')}>{node.label}</span>
              {roll ? <span className={progressTag()}>{roll.done}/{roll.total}</span> : <ProgressTag status={status} />}
              <span className={fileStats}>
                <span className="text-success">+{node.additions}</span>
                <span className="text-destructive">−{node.deletions}</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
