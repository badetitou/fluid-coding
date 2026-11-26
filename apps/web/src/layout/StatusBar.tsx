import { useState } from 'react';
import { apiMode } from '../api/client';
import { useReloadWorkspace, useWorkspace } from '../app/WorkspaceDataProvider';
import { StatusBarView } from './StatusBarView';

export function StatusBar() {
  const workspace = useWorkspace();
  const reload = useReloadWorkspace();
  const [refreshing, setRefreshing] = useState(false);
  const [refreshError, setRefreshError] = useState<string | null>(null);

  const refresh = async () => {
    if (refreshing) return;
    setRefreshing(true);
    setRefreshError(null);
    try {
      await reload();
    } catch (reason: unknown) {
      setRefreshError(reason instanceof Error ? reason.message : 'Could not reload the workspace.');
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <StatusBarView
      workspace={workspace}
      mode={apiMode}
      refreshing={refreshing}
      refreshError={refreshError}
      onRefresh={() => void refresh()}
    />
  );
}
