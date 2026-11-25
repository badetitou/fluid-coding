import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { FirstRunGate } from './app/FirstRunGate';
import { WorkspaceDataProvider } from './app/WorkspaceDataProvider';
import { Shell } from './layout/Shell';
import { NowPage } from './pages/NowPage';
import { StructurePage } from './pages/StructurePage';
import { CodePage } from './pages/CodePage';
import { ChangesPage } from './pages/ChangesPage';
import { TagsPage } from './pages/TagsPage';
import { TasksPage } from './pages/TasksPage';
import { AgentsPage } from './pages/AgentsPage';
import { SettingsPage } from './pages/SettingsPage';
import { SetupPage } from './pages/SetupPage';

export function App() {
  return (
    <BrowserRouter>
      <FirstRunGate>
        <WorkspaceDataProvider>
        <Routes>
          <Route element={<Shell />}>
            <Route index element={<NowPage />} />
            <Route path="structure" element={<StructurePage />} />
            <Route path="code" element={<CodePage />} />
            <Route path="changes" element={<ChangesPage />} />
            <Route path="tags" element={<TagsPage />} />
            <Route path="tasks" element={<TasksPage />} />
            <Route path="agents" element={<AgentsPage />} />
            <Route path="settings" element={<SettingsPage />} />
            <Route path="setup" element={<SetupPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
        </WorkspaceDataProvider>
      </FirstRunGate>
    </BrowserRouter>
  );
}
