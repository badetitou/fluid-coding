import { BrowserRouter, Navigate, Outlet, Route, Routes } from 'react-router-dom';
import { FirstRunGate } from './app/FirstRunGate';
import { WorkspaceDataProvider } from './app/WorkspaceDataProvider';
import { Shell } from './layout/Shell';
import { NowPage } from './pages/NowPage';
import { StructurePage } from './pages/StructurePage';
import { CodePage } from './pages/CodePage';
import { ChangesPage } from './pages/ChangesPage';
import { TagsPage } from './pages/TagsPage';
import { TasksPage } from './pages/TasksPage';
import { SettingsPage } from './pages/SettingsPage';
import { SetupPage } from './pages/SetupPage';
import { WelcomePage } from './pages/WelcomePage';

function WorkspaceDataLayout() {
  return (
    <WorkspaceDataProvider>
      <Outlet />
    </WorkspaceDataProvider>
  );
}

export function App() {
  return (
    <BrowserRouter>
      <FirstRunGate>
        <Routes>
          <Route path="welcome" element={<WelcomePage />} />
          <Route element={<WorkspaceDataLayout />}>
            <Route element={<Shell />}>
              <Route index element={<NowPage />} />
              <Route path="structure" element={<StructurePage />} />
              <Route path="code" element={<CodePage />} />
              <Route path="changes" element={<ChangesPage />} />
              <Route path="tags" element={<TagsPage />} />
              <Route path="tasks" element={<TasksPage />} />
              <Route path="agents" element={<Navigate to="/settings/agents" replace />} />
              <Route path="settings" element={<SettingsPage />} />
              <Route path="settings/agents" element={<SettingsPage />} />
              <Route path="setup" element={<SetupPage />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Route>
          </Route>
        </Routes>
      </FirstRunGate>
    </BrowserRouter>
  );
}
