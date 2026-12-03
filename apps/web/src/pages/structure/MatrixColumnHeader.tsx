import { shortLabel, type Column } from './model';

interface HeaderProps {
  column: Column;
  index: number;
  left: number;
  onToggleGroup: (group: string) => void;
}

/** One column header: the domain name (wrapped, never cut silently) and the group fold control. */
export function MatrixColumnHeader({ column, index, left, onToggleGroup }: HeaderProps) {
  const isGroup = column.kind === 'group';
  const name = isGroup ? column.label : shortLabel(column.label, column.group);
  const showFold = isGroup || column.groupStart;
  return (
    <div
      role="columnheader"
      aria-colindex={index + 2}
      className="mgrid-colhead"
      data-group={isGroup || undefined}
      style={{ transform: `translateX(${left}px)` }}
      title={isGroup ? `${column.label}: ${column.domainCount} domains` : column.label}
    >
      {showFold ? (
        <button
          type="button"
          tabIndex={-1}
          className="mgrid-fold"
          aria-expanded={!isGroup}
          aria-label={`${isGroup ? 'Expand' : 'Collapse'} group ${column.group}`}
          onClick={() => onToggleGroup(column.group)}
        >
          <span aria-hidden="true">{isGroup ? '▸' : '▾'}</span> {column.group}
          {isGroup ? <span className="mgrid-count">{column.domainCount}</span> : null}
        </button>
      ) : (
        <span className="mgrid-fold-spacer" />
      )}
      {isGroup ? null : <span className="mgrid-name">{name}</span>}
    </div>
  );
}
