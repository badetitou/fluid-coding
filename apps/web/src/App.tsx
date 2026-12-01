import { lazy, Suspense } from 'react';
import { BrowserRouter, Navigate, Outlet, Route, Routes, useLocation } from 'react-router-dom';
import { FirstRunGate } from './app/FirstRunGate';
import { WorkspaceDataProvider } from './app/WorkspaceDataProvider';
import { Shell } from './layout/Shell';
import { NowPage } from './pages/NowPage';
import { legacyRedirects } from './layout/navModel';
import { PairPage } from './pages/PairPage';
import { ReviewPage } from './pages/ReviewPage';

// Every route except the home page loads on demand, keeping the initial JS within the 150 KiB budget
// (docs/quality/performance.md). The home page stays eager because it is the first screen.
const StructurePage = lazy(() => import('./pages/StructurePage').then((module) => ({ default: module.StructurePage })));
const CodePage = lazy(() => import('./pages/CodePage').then((module) => ({ default: module.CodePage })));
const ChangesPage = lazy(() => import('./pages/ChangesPage').then((module) => ({ default: module.ChangesPage })));
const TagsPage = lazy(() => import('./pages/TagsPage').then((module) => ({ default: module.TagsPage })));
const TasksPage = lazy(() => import('./pages/TasksPage').then((module) => ({ default: module.TasksPage })));
const TeamsPage = lazy(() => import('./pages/TeamsPage').then((module) => ({ default: module.TeamsPage })));
const SetupPage = lazy(() => import('./pages/SetupPage').then((module) => ({ default: module.SetupPage })));
const WelcomePage = lazy(() => import('./pages/WelcomePage').then((module) => ({ default: module.WelcomePage })));
const SessionAnalysisPage = lazy(() => import('./pages/SessionAnalysisPage'));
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
                <Route index element={<KeepSearchRedirect to="changes" />} />
                <Route path="changes" element={<ChangesPage />} />
                <Route path="structure" element={<StructurePage />} />
                <Route path="analysis" element={<SessionAnalysisPage />} />
              </Route>
              <Route path="board" element={<TasksPage />} />
              <Route path="code" element={<CodePage />} />
              <Route path="tags" element={<TagsPage />} />
              <Route path="teams" element={<TeamsPage />} />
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
