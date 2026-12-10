import { NavLink } from 'react-router-dom';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { cn } from '@/lib/utils';
import type { ReviewTabsState } from './useReviewTabs';
import { pluginErrorLines, tabRenderer, unboundReason } from './tabsModel';

/**
 * The review bar: the registry's `review.tab` View plugins, with refused manifests listed below it.
 * A view that is not bound stays in the bar, dimmed, and says why on hover and on its page.
 */
export function ReviewTabsNav({ catalog, error }: ReviewTabsState) {
  const problems = catalog ? pluginErrorLines(catalog.errors) : [];
  return (
    <>
      <nav className="-mt-2 mb-4 flex gap-1 overflow-x-auto border-b" aria-label="Review sections">
        {catalog?.tabs.map((tab) => (
          <NavLink
            key={tab.id}
            to={tab.id}
            replace
            className={({ isActive }) =>
              cn(
                'relative flex-none rounded-t-sm px-3.5 py-2 text-sm font-semibold whitespace-nowrap outline-none transition-colors hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50',
                'after:absolute after:inset-x-2.5 after:-bottom-px after:h-0.5 after:origin-center after:scale-x-40 after:bg-primary after:opacity-0 after:transition-[opacity,transform] after:duration-150 motion-reduce:after:transition-none',
                isActive ? 'text-primary after:scale-x-100 after:opacity-100' : 'text-muted-foreground',
                tabRenderer(tab) === null && 'italic opacity-60',
              )
            }
            data-bound={tabRenderer(tab) !== null}
            title={tabRenderer(tab) === null ? unboundReason(tab) : undefined}
          >
            {tab.title}
          </NavLink>
        ))}
      </nav>
      {error ? (
        <Alert variant="destructive" role="alert" className="mb-3 px-3 py-2">
          <AlertDescription>Review tabs could not load: {error}</AlertDescription>
        </Alert>
      ) : null}
      {problems.length > 0 ? (
        <Alert variant="destructive" role="status" className="mb-3 px-3 py-2">
          <AlertDescription>
            <p>Some plugins were not loaded:</p>
            <ul className="m-0 list-disc pl-4.5">
              {problems.map((line) => (
                <li key={line}>
                  <code>{line}</code>
                </li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      ) : null}
    </>
  );
}
