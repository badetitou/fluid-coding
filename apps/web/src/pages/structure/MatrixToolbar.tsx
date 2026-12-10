import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { Filters, Matrix } from './model';

// Radix Select has no empty value, so "all languages" travels as a sentinel.
const ALL = '__all__';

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
      <Input
        type="search"
        className="max-w-80 flex-[1_1_200px] max-md:max-w-none"
        placeholder="Filter domains"
        aria-label="Filter domains"
        value={filters.text}
        onChange={(event) => onFilters({ ...filters, text: event.target.value })}
      />
      <Select
        value={filters.language ?? ALL}
        onValueChange={(value) => onFilters({ ...filters, language: value === ALL ? null : value })}
      >
        <SelectTrigger aria-label="Language" className="w-auto min-w-40">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={ALL}>All languages</SelectItem>
          {languages.map((report) => (
            <SelectItem key={report.language} value={report.language}>{report.language}</SelectItem>
          ))}
        </SelectContent>
      </Select>
      <div className="structure-actions">
        <Button type="button" variant="outline" size="xs" onClick={onExpandAll}>Expand groups</Button>
        <Button type="button" variant="outline" size="xs" onClick={onCollapseAll}>Collapse groups</Button>
      </div>
      <p className="structure-note structure-summary" role="status">{summary}</p>
    </div>
  );
}
