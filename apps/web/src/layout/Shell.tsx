import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { Outlet } from 'react-router-dom';
import { WorkspaceProvider } from '../app/WorkspaceProvider';
import { conversationHandoffEvent, openDockEvent, taskWorkStartedEvent } from '../lib/agentEvents';
import { shouldCloseDockOnEscape } from './dockEscape';
import { initialDockOpen } from './dockSheet';
import { NavRail } from './NavRail';
import { StatusBar } from './StatusBar';
import { TopBar } from './TopBar';
import { useRailPosition } from './useRailPosition';

// The agent workbench and its chat field load on demand, keeping the initial bundle within budget.
const AgentDock = lazy(() => import('../components/AgentDock').then((module) => ({ default: module.AgentDock })));

export function Shell() {
  const [dockOpen, setDockOpen] = useState(() => initialDockOpen(window.innerWidth));
  const railPosition = useRailPosition();
  const dockToggleRef = useRef<HTMLButtonElement>(null);

  // The toggle button stays mounted, so focusing it synchronously is safe.
  const closeDock = useCallback(() => {
    setDockOpen(false);
    dockToggleRef.current?.focus();
  }, []);

  useEffect(() => {
    if (!dockOpen) return undefined;
    const onKeyDown = (event: KeyboardEvent) => {
      const active = document.activeElement;
      const inside = active instanceof Element && active.closest('#agent-dock') !== null;
      if (shouldCloseDockOnEscape(event.key, event.defaultPrevented, inside)) {
        event.preventDefault();
        closeDock();
      }
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [dockOpen, closeDock]);

  useEffect(() => {
    const openForHandoff = () => setDockOpen(true);
    window.addEventListener(taskWorkStartedEvent, openForHandoff);
    window.addEventListener(conversationHandoffEvent, openForHandoff);
    window.addEventListener(openDockEvent, openForHandoff);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, openForHandoff);
      window.removeEventListener(conversationHandoffEvent, openForHandoff);
      window.removeEventListener(openDockEvent, openForHandoff);
    };
  }, []);

  return (
    <WorkspaceProvider>
      <div className="app-shell" data-rail-position={railPosition}>
        <a className="skip-link" href="#main">
          Skip to content
        </a>
        <TopBar
          dockOpen={dockOpen}
          onToggleDock={() => setDockOpen((open) => !open)}
          dockToggleRef={dockToggleRef}
        />
        <NavRail />
        <div className="shell-main">
          <div className="shell-body" data-dock={dockOpen ? 'open' : 'closed'}>
            <main id="main" className="shell-content" tabIndex={-1}>
              <Suspense fallback={null}>
                <Outlet />
              </Suspense>
            </main>
            {dockOpen ? <Suspense fallback={null}>
              <AgentDock onClose={closeDock} />
            </Suspense> : null}
          </div>
          <StatusBar />
        </div>
      </div>
    </WorkspaceProvider>
  );
}
