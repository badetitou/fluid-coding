import { Search } from 'lucide-react';
import type { TaskSource } from '@fluid-coding/contracts';
import { Input } from './ui/input';
import { ToggleGroup, ToggleGroupItem } from './ui/toggle-group';

type SourceFilter = TaskSource | 'all';

const sources: SourceFilter[] = ['all', 'local', 'github', 'gitlab'];
const sourceLabels: Record<SourceFilter, string> = { all: 'All', local: 'Local', github: 'GitHub', gitlab: 'GitLab' };

interface TaskToolbarProps {
  search: string;
  onSearch: (value: string) => void;
  source: SourceFilter;
  onSource: (value: SourceFilter) => void;
}

/** Search box and source filter above the board. The filter always keeps one value selected. */
export function TaskToolbar({ search, onSearch, source, onSource }: TaskToolbarProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3.5">
      <div className="relative w-full max-w-sm min-w-0 max-sm:max-w-none">
        <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" aria-hidden="true" />
        <Input
          className="pl-8"
          type="search"
          value={search}
          onChange={(event) => onSearch(event.target.value)}
          placeholder="Search title, body or label"
          aria-label="Search tasks"
        />
      </div>
      <ToggleGroup
        type="single"
        variant="outline"
        size="sm"
        value={source}
        onValueChange={(value) => value && onSource(value as SourceFilter)}
        aria-label="Filter by source"
      >
        {sources.map((value) => (
          <ToggleGroupItem key={value} value={value}>
            {sourceLabels[value]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  );
}
