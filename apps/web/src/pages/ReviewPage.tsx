import { NavLink, Outlet } from 'react-router-dom';
import { reviewTabs } from '../layout/navModel';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DecisionBar } from './review/DecisionBar';
import { decisionPlan } from './review/model';
import { useDecision } from './review/useDecision';
import { ReviewScopeBar } from './review/ReviewScopeBar';
import { useReviewScope } from './review/useReviewScope';

/** One review page: Changes, Structure and Session analysis share the active review scope (ADR-0043, ADR-0056). */
export function ReviewPage() {
  const scope = useReviewScope();
  const { fileChanges } = useWorkspace();
  const decision = useDecision({ task: scope.task, leave: scope.back, refreshTask: scope.refreshTask });
  return (
    <div className="review-page">
      <ReviewScopeBar
        state={scope.state}
        title={scope.title}
        error={scope.error}
        missing={scope.missing}
        leaving={scope.leaving}
        onBack={() => void scope.back()}
      />
      <nav className="review-tabs" aria-label="Review sections">
        {reviewTabs.map((tab) => (
          <NavLink key={tab.to} to={tab.to} replace className="review-tab">
            {tab.label}
          </NavLink>
        ))}
      </nav>
      <Outlet />
      {scope.task ? (
        <DecisionBar task={scope.task} plan={decisionPlan(scope.task, fileChanges.length)} decision={decision} />
      ) : null}
    </div>
  );
}
