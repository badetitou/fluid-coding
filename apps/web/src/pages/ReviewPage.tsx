import { Outlet } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DecisionBar } from './review/DecisionBar';
import { decisionPlan } from './review/model';
import { useDecision } from './review/useDecision';
import { useReviewForge } from './review/useReviewForge';
import { useReviewScope } from './review/useReviewScope';
import { ReviewTabsNav } from './review/ReviewTabsNav';
import { useReviewTabs } from './review/useReviewTabs';

/** One review page: its tabs come from the review-tab plugin catalog and share the active review scope (ADR-0043, ADR-0056). */
export function ReviewPage() {
  const scope = useReviewScope();
  const tabs = useReviewTabs();
  const { fileChanges } = useWorkspace();
  const forge = useReviewForge(scope.task?.key);
  const decision = useDecision({ task: scope.task, leave: scope.back, refreshTask: scope.refreshTask });
  // The workspace reloads after the scope switches: judge the diff only once the workspace and task agree.
  const diffLoaded = !scope.leaving && scope.state?.active?.taskKey === scope.task?.key;
  return (
    <div className="review-page">
      <ReviewTabsNav catalog={tabs.catalog} error={tabs.error} />
      <Outlet context={tabs.catalog} />
      {scope.task ? (
        <DecisionBar task={scope.task} plan={decisionPlan(scope.task, diffLoaded ? fileChanges.length : null, forge)} decision={decision} />
      ) : null}
    </div>
  );
}
