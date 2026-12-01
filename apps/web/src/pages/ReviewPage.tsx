import { NavLink, Outlet } from 'react-router-dom';
import { reviewTabs } from '../layout/navModel';

/** One review page: Changes, Structure and Session analysis share the active review scope (ADR-0043). */
export function ReviewPage() {
  return (
    <div className="review-page">
      <nav className="review-tabs" aria-label="Review sections">
        {reviewTabs.map((tab) => (
          <NavLink key={tab.to} to={tab.to} className="review-tab">
            {tab.label}
          </NavLink>
        ))}
      </nav>
      <Outlet />
    </div>
  );
}
