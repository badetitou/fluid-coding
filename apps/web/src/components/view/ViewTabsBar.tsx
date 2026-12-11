import { NavLink, useLocation } from 'react-router-dom';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { cn } from '@/lib/utils';

/** One tab of a page's bar: its URL segment, its label and whether it can render. */
export interface ViewTabItem {
  id: string;
  title: string;
  /** Dimmed and italic: listed, but it cannot render yet. */
  dimmed?: boolean;
  /** Shown on hover, such as why a tab is dimmed. */
  hint?: string;
}

interface ViewTabsBarProps {
  /** Names the bar for screen readers, such as "Review sections". */
  label: string;
  items: ViewTabItem[];
}

/**
 * The tab bar of a page of views (Review, AI review). Each tab is a shadcn tab whose trigger renders
 * a router link, so the URL is the selection and the bar stays in step with the route.
 */
export function ViewTabsBar({ label, items }: ViewTabsBarProps) {
  // The active tab is the last URL segment; links are relative, so the segment is the tab's id.
  const { pathname, search } = useLocation();
  const active = pathname.split('/').filter(Boolean).pop() ?? '';
  return (
    <Tabs value={active} className="-mt-2 mb-4">
      <TabsList variant="line" aria-label={label} className="w-full justify-start overflow-x-auto rounded-none border-b p-0">
        {items.map((item) => (
          <TabsTrigger
            key={item.id}
            value={item.id}
            asChild
            className={cn('flex-none rounded-t-sm px-3.5 py-2 text-sm font-semibold', item.dimmed && 'italic opacity-60')}
          >
            {/* The query (the selected sessions, the review scope) follows the tab. */}
            <NavLink to={{ pathname: item.id, search }} replace title={item.hint} data-bound={!item.dimmed}>
              {item.title}
            </NavLink>
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}
