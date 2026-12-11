import { lazy, Suspense } from 'react';
import { BrowserRouter, Navigate, Outlet, Route, Routes, useLocation } from 'react-router-dom';
import { FirstRunGate } from './app/FirstRunGate';
import { WorkspaceDataProvider } from './app/WorkspaceDataProvider';
import { Shell } from './layout/Shell';
import { NowPage } from './pages/NowPage';
import { legacyRedirects } from './layout/navModel';
import { PairPage } from './pages/PairPage';
import { ReviewPage } from './pages/ReviewPage';
import { ReviewTabRoute } from './pages/review/ReviewTabRoute';
import { AiReviewPage, AiViewRoute } from './pages/aiReview/AiReviewPage';

// Every route except the home page loads on demand, keeping the initial JS within the 150 KiB budget
// (docs/quality/performance.md). The home page stays eager because it is the first screen.
const TasksPage = lazy(() => import('./pages/TasksPage').then((module) => ({ default: module.TasksPage })));
const MarketplacePage = lazy(() =>
  import('./pages/marketplace/MarketplacePage').then((module) => ({ default: module.MarketplacePage })),
);
const TagsPage = lazy(() => import('./pages/tags/TagsPage').then((module) => ({ default: module.TagsPage })));
const SetupPage = lazy(() => import('./pages/SetupPage').then((module) => ({ default: module.SetupPage })));
const WelcomePage = lazy(() => import('./pages/WelcomePage').then((module) => ({ default: module.WelcomePage })));
const SettingsPage = lazy(() => import('./pages/SettingsPage'));

/** Old routes keep their query (?patch=, ?ids=) so a bookmark still lands on the same review scope. */
function KeepSearchRedirect({ to }: { to: string }) {
  const { search } = useLocation();
  return <Navigate to={`${to}${search}`} replace />;
}

function WorkspaceDataLayout() {
  return (
    <WorkspaceDataProvider>
      <Outlet />
    </WorkspaceDataProvider>
  );
}

// /pair runs before the phone has a session, so it sits outside the first-run gate and the data providers.
export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="pair" element={<PairPage />} />
        <Route path="*" element={<AppRoutes />} />
      </Routes>
    </BrowserRouter>
  );
}

function AppRoutes() {
  return (
      <FirstRunGate>
        <Routes>
          <Route path="welcome" element={<Suspense fallback={null}><WelcomePage /></Suspense>} />
          <Route path="setup" element={<Suspense fallback={null}><SetupPage /></Suspense>} />
          <Route element={<WorkspaceDataLayout />}>
            <Route element={<Shell />}>
              <Route index element={<NowPage />} />
              <Route path="review" element={<ReviewPage />}>
                <Route index element={<ReviewTabRoute />} />
                <Route path=":tab" element={<ReviewTabRoute />} />
              </Route>
              <Route path="ai-review" element={<AiReviewPage />}>
                <Route index element={<AiViewRoute />} />
                <Route path=":view" element={<AiViewRoute />} />
              </Route>
              <Route path="board" element={<TasksPage />} />
              <Route path="plugins" element={<MarketplacePage />} />
              <Route path="tags" element={<TagsPage />} />
              <Route path="agents" element={<Navigate to="/settings/agents" replace />} />
              {Object.entries(legacyRedirects).map(([from, to]) => (
                <Route key={from} path={from.slice(1)} element={<KeepSearchRedirect to={to} />} />
              ))}
              <Route path="settings" element={<SettingsPage />} />
              <Route path="settings/agents" element={<SettingsPage />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Route>
          </Route>
        </Routes>
      </FirstRunGate>
  );
}
