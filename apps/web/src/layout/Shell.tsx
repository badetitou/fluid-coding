import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { Outlet } from 'react-router-dom';
import { WorkspaceProvider } from '../app/WorkspaceProvider';
import {
  conversationHandoffEvent, newTaskEvent, openDockEvent, takeNewTaskOpener, taskWorkStartedEvent,
} from '../lib/agentEvents';
import { IntakeProvider } from '../components/agent/IntakeProvider';
import { AttachmentsProvider } from '../components/agent/AttachmentsProvider';
import { focusAfterClose } from '../components/agent/intakeModel';
import { InspectorHost } from '../inspector';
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

  useEffect(() => {
    const openForHandoff = () => setDockOpen(true);
    window.addEventListener(taskWorkStartedEvent, openForHandoff);
    window.addEventListener(conversationHandoffEvent, openForHandoff);
    window.addEventListener(openDockEvent, openForHandoff);
    window.addEventListener(newTaskEvent, openForHandoff);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, openForHandoff);
      window.removeEventListener(conversationHandoffEvent, openForHandoff);
      window.removeEventListener(openDockEvent, openForHandoff);
      window.removeEventListener(newTaskEvent, openForHandoff);
    };
  }, []);

  // Closing the panel from inside it destroys the focused control: give focus back to whatever asked
  // for the panel (Home or Board "New task"), else to the panel toggle.
  const wasOpen = useRef(dockOpen);
  useEffect(() => {
    const closed = wasOpen.current && !dockOpen;
    wasOpen.current = dockOpen;
    if (!closed) return;
    const active = document.activeElement;
    const lost = !active || active === document.body;
    focusAfterClose(lost, takeNewTaskOpener(), document.querySelector<HTMLElement>('.dock-toggle'))?.focus();
  }, [dockOpen]);

  return (
    <WorkspaceProvider>
      <AttachmentsProvider>
        <IntakeProvider>
          <div className="app-shell" data-rail-position={railPosition}>
            <a className="skip-link" href="#main">
              Skip to content
            </a>
            <TopBar dockOpen={dockOpen} onToggleDock={() => setDockOpen((open) => !open)} />
            <NavRail />
            <div className="shell-main">
              <div className="shell-body" data-dock={dockOpen ? 'open' : 'closed'}>
                <main id="main" className="shell-content" tabIndex={-1}>
                  <Suspense fallback={null}>
                    <Outlet />
                  </Suspense>
                </main>
                {dockOpen ? <Suspense fallback={null}>
                  <AgentDock onClose={() => setDockOpen(false)} />
                </Suspense> : null}
              </div>
              <StatusBar />
            </div>
          </div>
          <InspectorHost />
        </IntakeProvider>
      </AttachmentsProvider>
    </WorkspaceProvider>
  );
}
