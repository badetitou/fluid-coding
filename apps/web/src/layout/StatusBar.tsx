import { apiMode } from '../api/client';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { StatusBarView } from './StatusBarView';

export function StatusBar() {
  const workspace = useWorkspace();
  return <StatusBarView workspace={workspace} mode={apiMode} />;
}
