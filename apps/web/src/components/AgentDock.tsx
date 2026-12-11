import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { useAgentWorkbench } from '../hooks/useAgentWorkbench';
import {
  conversationHandoffEvent,
  takePendingConversationHandoff,
  taskWorkStartedEvent,
  takePendingTaskWork,
  newTaskEvent,
  takePendingNewTask,
  type ConversationHandoff,
  type TaskWorkStarted,
} from '../lib/agentEvents';
import { agentIdentity } from '../lib/agentIdentity';
import { useIntake } from './agent/IntakeProvider';
import { toggledSheet, type DockSheet } from '../layout/dockSheet';
import { useDockFrame } from '../layout/useDockFrame';
import { usePhoneSheet } from '../layout/usePhoneSheet';
import { DockHeader } from './agent/DockHeader';
import { DockChat } from './agent/DockChat';
import { useDockMode } from './agent/useDockMode';
import { DockResizer } from './agent/DockResizer';
import { useDockWidth } from './agent/useDockWidth';
import { ChatHistory } from './agent/ChatHistory';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';

const noticeClass = 'mx-3.5 mt-2.5 rounded-md border border-primary/45 bg-primary/10 px-2.5 py-2 text-sm text-primary';

interface AgentDockProps { onClose(): void; }
type DockTab = 'chat' | 'history';

export function AgentDock({ onClose }: AgentDockProps) {
  const [tab, setTab] = useState<DockTab>('chat');
  const [sheet, setSheet] = useState<DockSheet>('peek');
  const dockRef = useRef<HTMLElement>(null);
  const phone = usePhoneSheet();
  const workbench = useAgentWorkbench();
  const dockMode = useDockMode(workbench.setTrust);
  const { choose: chooseMode, showConversation } = dockMode;
  const [focusRequest, setFocusRequest] = useState(0);
  const intakeInput = useRef<HTMLTextAreaElement>(null);
  const intake = useIntake();
  const dockWidth = useDockWidth();
  const { state } = workbench;
  const identity = agentIdentity(state.settings);
  // A Start work run keeps its conversation pending after the request returned: that is still work.
  const activeRunning = state.busy || Boolean(state.turns.at(-1)?.pending);
  const status = activeRunning ? 'Working' : identity.configured ? 'Ready' : 'Setup needed';
  // On a phone the dock is a full-screen sheet pinned to the visual viewport, above the on-screen keyboard.
  useDockFrame(dockRef, phone, onClose);
  const dockStyle = { '--dock-width': `${dockWidth.width}px` } as CSSProperties;

  useEffect(() => {
    const showRun = (conversationId: string) => {
      setTab('chat');
      showConversation();
      void workbench.openSession(conversationId);
    };
    const onTaskWorkStarted = (event: Event) => {
      const detail = (event as CustomEvent<TaskWorkStarted>).detail;
      if (detail) {
        takePendingTaskWork();
        showRun(detail.conversationId);
      }
    };
    const onConversationHandoff = (event: Event) => {
      const detail = (event as CustomEvent<ConversationHandoff>).detail;
      if (detail) {
        takePendingConversationHandoff();
        showRun(detail.conversationId);
      }
    };
    // Home and Board "New task": Create a task, selected and focused, the panel as a full sheet on a phone.
    const showNewTask = () => {
      takePendingNewTask();
      setTab('chat');
      chooseMode('task');
      setSheet('full');
      setFocusRequest((count) => count + 1);
    };
    if (takePendingNewTask()) showNewTask();
    window.addEventListener(newTaskEvent, showNewTask);
    const waitingWork = takePendingTaskWork();
    const waitingConversation = takePendingConversationHandoff();
    if (waitingWork) showRun(waitingWork.conversationId);
    if (waitingConversation) showRun(waitingConversation.conversationId);
    window.addEventListener(taskWorkStartedEvent, onTaskWorkStarted);
    window.addEventListener(conversationHandoffEvent, onConversationHandoff);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, onTaskWorkStarted);
      window.removeEventListener(conversationHandoffEvent, onConversationHandoff);
      window.removeEventListener(newTaskEvent, showNewTask);
    };
  }, [workbench.openSession, chooseMode, showConversation]);

  // The field exists once the Chat tab shows the Create a task mode: focus it after that render.
  useEffect(() => {
    if (focusRequest > 0) intakeInput.current?.focus();
  }, [focusRequest]);

  return (
    <aside ref={dockRef} className="agent-dock" id="agent-dock" aria-label="AI coding assistant"
      data-sheet={sheet} data-phone={phone || undefined} style={dockStyle}
      role={phone ? 'dialog' : undefined} aria-modal={phone || undefined} tabIndex={phone ? -1 : undefined}>
      <DockResizer width={dockWidth.width} onResize={dockWidth.resize}
        onCommit={dockWidth.commit} onReset={dockWidth.reset} />
      <DockHeader configured={identity.configured} label={identity.label} status={status}
        sheetFull={sheet === 'full'} onNewConversation={() => { workbench.reset(); setTab('chat'); }}
        onToggleSheet={() => setSheet(toggledSheet)} onClose={onClose} />

      <Tabs value={tab} onValueChange={(next) => setTab(next as DockTab)} className="gap-0 border-b px-3 pt-1.5 in-data-[keyboard]:hidden">
        <TabsList variant="line" aria-label="Agent views" className="h-auto w-full justify-start">
          {(['chat', 'history'] as DockTab[]).map((item) => (
            <TabsTrigger key={item} value={item} className="h-auto flex-none px-2.5 py-2 text-sm">
              {item === 'chat' ? 'Chat' : 'History'}
              {item === 'history' && state.sessions.length > 0 ? (
                <b className="min-w-4 rounded-full bg-info/15 px-1 text-xs leading-4 font-normal text-info">{state.sessions.length}</b>
              ) : null}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>

      {state.error ? (
        <p role="alert" className="mx-3.5 mt-2.5 rounded-md border border-destructive/45 bg-destructive/10 px-3 py-2 text-sm text-destructive">{state.error}</p>
      ) : null}
      {state.notice ? <p className={noticeClass}>{state.notice}</p> : null}

      {tab === 'chat' ? (
        <DockChat workbench={workbench} intake={intake} mode={dockMode.mode} onMode={chooseMode}
          inputRef={intakeInput} />
      ) : null}

      {tab === 'history' ? (
        <ChatHistory sessions={state.sessions} activeId={state.activeConversationId} activeRunning={activeRunning}
          onRefresh={workbench.refreshSessions}
          onOpen={(id) => { void workbench.openSession(id); setTab('chat'); showConversation(); }}
          onRename={(id, title) => void workbench.renameSession(id, title)}
          onDelete={(id) => void workbench.deleteSession(id)} />
      ) : null}

      <footer className="flex justify-between gap-2 border-t border-line-soft px-3.5 py-2 pb-[calc(0.5rem+var(--safe-bottom))] text-sm text-muted-foreground in-data-[keyboard]:hidden">
        <span>Context stays in this workspace</span>
        <Link to="/agents" className="text-primary hover:underline">Configure</Link>
      </footer>
    </aside>
  );
}
