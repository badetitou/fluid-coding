import { NavLink } from 'react-router-dom';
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
      <nav className="review-tabs" aria-label="Review sections">
        {catalog?.tabs.map((tab) => (
          <NavLink
            key={tab.id}
            to={tab.id}
            replace
            className="review-tab"
            data-bound={tabRenderer(tab) !== null}
            title={tabRenderer(tab) === null ? unboundReason(tab) : undefined}
          >
            {tab.title}
          </NavLink>
        ))}
      </nav>
      {error ? (
        <p className="settings-error" role="alert">
          Review tabs could not load: {error}
        </p>
      ) : null}
      {problems.length > 0 ? (
        <div className="settings-error" role="status">
          <p>Some plugins were not loaded:</p>
          <ul>
            {problems.map((line) => (
              <li key={line}>
                <code>{line}</code>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </>
  );
}
