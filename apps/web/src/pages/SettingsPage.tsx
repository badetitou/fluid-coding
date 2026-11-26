import { useLocation } from 'react-router-dom';
import { SettingsWorkspace } from '../settings/SettingsWorkspace';

/** Route entry point for General, Project and Agents settings. */
export function SettingsPage() {
  const location = useLocation();
  const initialTab = location.pathname.endsWith('/agents') ? 'agents' : 'general';
  return <SettingsWorkspace initialTab={initialTab} />;
}

export default SettingsPage;
