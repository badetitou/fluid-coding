import { useState } from 'react';
import { Link, Outlet } from 'react-router-dom';
import { WorkspaceProvider } from '../app/WorkspaceProvider';
import { AgentDock } from '../components/AgentDock';
import { NavRail } from './NavRail';
import { StatusBar } from './StatusBar';
import { TopBar } from './TopBar';
import { useRailPosition } from './useRailPosition';

export function Shell() {
  const [dockOpen, setDockOpen] = useState(true);
  const railPosition = useRailPosition();

  return (
    <WorkspaceProvider>
      <div className="app-shell" data-rail-position={railPosition}>
        <a className="skip-link" href="#main">
          Skip to content
        </a>
        <NavRail />
        <div className="shell-main">
          <TopBar dockOpen={dockOpen} onToggleDock={() => setDockOpen((open) => !open)} />
          <div className="shell-body" data-dock={dockOpen ? 'open' : 'closed'}>
            <main id="main" className="shell-content" tabIndex={-1}>
              <Outlet />
            </main>
            {dockOpen ? <AgentDock onClose={() => setDockOpen(false)} /> : null}
          </div>
          <StatusBar />
          <footer className="shell-footer">
            <Link className="quiet-link" to="/setup">
              Reconfigure this project
            </Link>
          </footer>
        </div>
      </div>
    </WorkspaceProvider>
  );
}
