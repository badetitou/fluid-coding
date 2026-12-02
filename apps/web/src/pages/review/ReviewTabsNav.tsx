import { NavLink } from 'react-router-dom';
import type { ReviewTabsState } from './useReviewTabs';
import { pluginErrorLines } from './tabsModel';

/** The review tab bar, built from the plugin catalog, with refused plugins listed below it. */
export function ReviewTabsNav({ catalog, error }: ReviewTabsState) {
  const problems = catalog ? pluginErrorLines(catalog.errors) : [];
  return (
    <>
      <nav className="review-tabs" aria-label="Review sections">
        {catalog?.tabs.map((tab) => (
          <NavLink key={tab.id} to={tab.id} replace className="review-tab">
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
          <p>Some review-tab plugins were not loaded:</p>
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
