import { useEffect, useState } from 'react';
import { Outlet } from 'react-router-dom';
import { WorkspaceProvider } from '../app/WorkspaceProvider';
import { AgentDock } from '../components/AgentDock';
import { openDockEvent, taskWorkStartedEvent } from '../lib/agentEvents';
import { initialDockOpen } from './dockSheet';
import { NavRail } from './NavRail';
import { StatusBar } from './StatusBar';
import { TopBar } from './TopBar';
import { useRailPosition } from './useRailPosition';

export function Shell() {
  const [dockOpen, setDockOpen] = useState(() => initialDockOpen(window.innerWidth));
  const railPosition = useRailPosition();

  useEffect(() => {
    const openForTask = () => setDockOpen(true);
    window.addEventListener(taskWorkStartedEvent, openForTask);
    window.addEventListener(openDockEvent, openForTask);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, openForTask);
      window.removeEventListener(openDockEvent, openForTask);
    };
  }, []);

  return (
    <WorkspaceProvider>
      <div className="app-shell" data-rail-position={railPosition}>
        <a className="skip-link" href="#main">
          Skip to content
        </a>
        <TopBar dockOpen={dockOpen} onToggleDock={() => setDockOpen((open) => !open)} />
        <NavRail />
        <div className="shell-main">
          <div className="shell-body" data-dock={dockOpen ? 'open' : 'closed'}>
            <main id="main" className="shell-content" tabIndex={-1}>
              <Outlet />
            </main>
            {dockOpen ? <AgentDock onClose={() => setDockOpen(false)} /> : null}
          </div>
          <StatusBar />
        </div>
      </div>
    </WorkspaceProvider>
  );
}
