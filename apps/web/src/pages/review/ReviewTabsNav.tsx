import { Alert, AlertDescription } from '@/components/ui/alert';
import { ViewTabsBar } from '../../components/view/ViewTabsBar';
import type { ReviewTabsState } from './useReviewTabs';
import { pluginErrorLines, tabRenderer, unboundReason } from './tabsModel';

/**
 * The review bar: the registry's `review.tab` View plugins, with refused manifests listed below it.
 * A view that is not bound stays in the bar, dimmed, and says why on hover and on its page.
 */
export function ReviewTabsNav({ catalog, error }: ReviewTabsState) {
  const problems = catalog ? pluginErrorLines(catalog.errors) : [];
  const items = (catalog?.tabs ?? []).map((tab) => {
    const dimmed = tabRenderer(tab) === null;
    return { id: tab.id, title: tab.title, dimmed, hint: dimmed ? unboundReason(tab) : undefined };
  });
  return (
    <>
      <ViewTabsBar label="Review sections" items={items} />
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
