import type { Filters, Matrix } from './model';

interface ToolbarProps {
  filters: Filters;
  languages: Matrix['languages'];
  onFilters: (filters: Filters) => void;
  onExpandAll: () => void;
  onCollapseAll: () => void;
  summary: string;
}

/** Filter box, language filter and group folding; the impact overlay is a view setting, not a toolbar switch. */
export function MatrixToolbar({ filters, languages, onFilters, onExpandAll, onCollapseAll, summary }: ToolbarProps) {
  return (
    <div className="structure-toolbar" role="search">
      <input
        type="search"
        className="search-input structure-filter"
        placeholder="Filter domains"
        aria-label="Filter domains"
        value={filters.text}
        onChange={(event) => onFilters({ ...filters, text: event.target.value })}
      />
      <select
        className="search-input structure-select"
        aria-label="Language"
        value={filters.language ?? ''}
        onChange={(event) => onFilters({ ...filters, language: event.target.value || null })}
      >
        <option value="">All languages</option>
        {languages.map((report) => (
          <option key={report.language} value={report.language}>{report.language}</option>
        ))}
      </select>
      <div className="structure-actions">
        <button type="button" className="btn btn-small" onClick={onExpandAll}>Expand groups</button>
        <button type="button" className="btn btn-small" onClick={onCollapseAll}>Collapse groups</button>
      </div>
      <p className="structure-note structure-summary" role="status">{summary}</p>
    </div>
  );
}
