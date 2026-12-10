import { apiMode } from '../api/client';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { StatusBarView } from './StatusBarView';
import { useModelProcessing } from './useModelProcessing';

export function StatusBar() {
  const workspace = useWorkspace();
  const processing = useModelProcessing();
  return <StatusBarView workspace={workspace} mode={apiMode} processing={processing} />;
}
