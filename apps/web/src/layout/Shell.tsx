import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { Outlet } from 'react-router-dom';
import { cn } from '@/lib/utils';
import { NowProvider } from '../app/NowProvider';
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
import { appShell, shellBody, shellBodySheetFull, shellContent, shellMain } from './shellStyles';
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
    focusAfterClose(lost, takeNewTaskOpener(), document.querySelector<HTMLElement>('[data-dock-toggle]'))?.focus();
  }, [dockOpen]);

  return (
    <WorkspaceProvider>
      <NowProvider>
        <AttachmentsProvider>
          <IntakeProvider>
            <div className={appShell(railPosition)} data-rail-position={railPosition}>
              <a
                className="sr-only focus:not-sr-only focus:absolute focus:top-2 focus:left-2 focus:z-100 focus:rounded-sm focus:bg-primary focus:px-3.5 focus:py-2 focus:font-bold focus:text-primary-foreground"
                href="#main"
              >
                Skip to content
              </a>
              <TopBar dockOpen={dockOpen} onToggleDock={() => setDockOpen((open) => !open)} />
              <NavRail railPosition={railPosition} />
              <div className={shellMain(railPosition)}>
                <div className={cn(shellBody, shellBodySheetFull)} data-dock={dockOpen ? 'open' : 'closed'}>
                  <main id="main" className={shellContent} tabIndex={-1}>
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
      </NowProvider>
    </WorkspaceProvider>
  );
}
