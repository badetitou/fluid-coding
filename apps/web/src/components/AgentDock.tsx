import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { useAgentWorkbench } from '../hooks/useAgentWorkbench';
import { useWorkspaceFiles } from '../hooks/useWorkspaceFiles';
import {
  conversationHandoffEvent,
  takePendingConversationHandoff,
  taskWorkStartedEvent,
  takePendingTaskWork,
  type ConversationHandoff,
  type TaskWorkStarted,
} from '../lib/agentEvents';
import { agentIdentity, displayAgent } from '../lib/agentIdentity';
import { toggledSheet, type DockSheet } from '../layout/dockSheet';
import { AgentActivity } from './agent/AgentActivity';
import { AgentRunForm } from './agent/AgentRunForm';
import { AttachButton } from './agent/AttachButton';
import { AttachmentTray } from './agent/AttachmentTray';
import { ChatWelcome } from './agent/ChatWelcome';
import { DockResizer } from './agent/DockResizer';
import { useDockWidth } from './agent/useDockWidth';
import { ChatHistory } from './agent/ChatHistory';
import { CheckpointPanel } from './agent/CheckpointPanel';
import { NarrativePanel } from './agent/NarrativePanel';
import { PatchList } from './agent/PatchList';

interface AgentDockProps { onClose(): void; }
type DockTab = 'chat' | 'changes' | 'history';

export function AgentDock({ onClose }: AgentDockProps) {
  const [tab, setTab] = useState<DockTab>('chat');
  const [sheet, setSheet] = useState<DockSheet>('peek');
  const workbench = useAgentWorkbench();
  const workspace = useWorkspaceFiles();
  const dockWidth = useDockWidth();
  const { state } = workbench;
  const patches = state.response?.patches ?? [];
  const identity = agentIdentity(state.settings);
  // A Start work run keeps its conversation pending after the request returned: that is still work.
  const running = state.busy || Boolean(state.turns.at(-1)?.pending);
  const status = running ? 'Working' : identity.configured ? 'Ready' : 'Setup needed';
  const dockStyle = { '--dock-width': `${dockWidth.width}px` } as CSSProperties;

  useEffect(() => {
    const showRun = (conversationId: string) => {
      setTab('chat');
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
    const waitingWork = takePendingTaskWork();
    const waitingConversation = takePendingConversationHandoff();
    if (waitingWork) showRun(waitingWork.conversationId);
    if (waitingConversation) showRun(waitingConversation.conversationId);
    window.addEventListener(taskWorkStartedEvent, onTaskWorkStarted);
    window.addEventListener(conversationHandoffEvent, onConversationHandoff);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, onTaskWorkStarted);
      window.removeEventListener(conversationHandoffEvent, onConversationHandoff);
    };
  }, [workbench.openSession]);

  return (
    <aside className="agent-dock" id="agent-dock" aria-label="AI coding assistant" data-sheet={sheet} style={dockStyle}>
      <DockResizer width={dockWidth.width} onResize={dockWidth.resize}
        onCommit={dockWidth.commit} onReset={dockWidth.reset} />
      <header className="dock-head">
        <div className="dock-identity">
          <span className="assistant-mark" aria-hidden="true">✦</span>
          <div><strong>Fluid Agent</strong><span>
            <i data-state={identity.configured ? 'ready' : 'idle'} /> {status} · {identity.label}
          </span></div>
        </div>
        <div className="dock-head-actions">
          <button type="button" className="icon-btn" onClick={() => { workbench.reset(); setTab('chat'); }}
            aria-label="New conversation" title="New conversation">＋</button>
          <button type="button" className="icon-btn dock-sheet-toggle" onClick={() => setSheet(toggledSheet)}
            aria-pressed={sheet === 'full'} title={sheet === 'full' ? 'Show the page' : 'Expand'}
            aria-label={sheet === 'full' ? 'Show the page behind the agent' : 'Expand the agent'}>
            {sheet === 'full' ? '⌄' : '⌃'}</button>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Close agent dock">×</button>
        </div>
      </header>

      <nav className="dock-tabs" aria-label="Agent views">
        {(['chat', 'changes', 'history'] as DockTab[]).map((item) => (
          <button key={item} type="button" data-active={tab === item} onClick={() => setTab(item)}>
            {item === 'chat' ? 'Chat' : item === 'changes' ? 'Changes' : 'History'}
            {item === 'changes' && patches.length > 0 ? <b>{patches.length}</b> : null}
            {item === 'history' && state.sessions.length > 0 ? <b>{state.sessions.length}</b> : null}
          </button>
        ))}
      </nav>

      {state.error ? <p className="task-error dock-error">{state.error}</p> : null}
      {state.notice ? <p className="dock-notice">{state.notice}</p> : null}

      {tab === 'chat' ? (
        <>
          <div className="dock-scroll chat-scroll">
            {state.turns.length === 0 && !state.submittedPrompt ? <ChatWelcome /> : null}
            <AgentActivity turns={state.turns} pendingPrompt={state.submittedPrompt}
              agent={displayAgent(state.response?.agent ?? state.pluginId, identity)} busy={running}
              conversationId={state.activeConversationId} />
            {patches.length > 0 ? (
              <button type="button" className="change-summary" onClick={() => setTab('changes')}>
                <span className="change-summary-icon">⌁</span>
                <span><strong>{patches.length} proposed change{patches.length === 1 ? '' : 's'}</strong>
                  <small>Review the diff before applying</small></span><b>Review</b>
              </button>
            ) : null}
          </div>
          <AgentRunForm state={{ identity, settings: state.settings, taskKey: state.taskKey,
            prompt: state.prompt, trust: state.trust, busy: running, files: workspace.files.map((file) => file.path) }}
            actions={{ onTaskKey: workbench.setTaskKey, onPrompt: workbench.setPrompt,
              onTrust: workbench.setTrust, onProvider: workbench.setProvider,
              onModel: workbench.setModel, onRun: () => void workbench.run(), onStop: () => void workbench.stop() }}
            attach={<AttachmentTray attachments={workbench.attachments.attachments} error={workbench.attachments.error}
              onRemove={workbench.removeAttachment} />}
            attachButton={<AttachButton count={workbench.attachments.attachments.length} busy={workbench.attachments.busy}
              onPick={() => void workbench.pickAttachment()} />} />
        </>
      ) : null}

      {tab === 'changes' ? (
        <div className="dock-scroll">
          <PatchList patches={patches} trust={state.trust} applied={state.applied}
            onApply={(patch) => void workbench.apply(patch)} />
          <CheckpointPanel checkpoints={state.checkpoints}
            onRestore={(checkpoint) => void workbench.restore(checkpoint)} />
          <NarrativePanel pluginId={state.narrativeId} response={state.narrative} busy={state.busy}
            onPlugin={workbench.setNarrativeId} onNarrate={() => void workbench.narrate()} />
        </div>
      ) : null}

      {tab === 'history' ? (
        <ChatHistory sessions={state.sessions} activeId={state.activeConversationId}
          onOpen={(id) => { void workbench.openSession(id); setTab('chat'); }}
          onRename={(id, title) => void workbench.renameSession(id, title)}
          onDelete={(id) => void workbench.deleteSession(id)} />
      ) : null}

      <footer className="dock-foot"><span>Context stays in this workspace</span><Link to="/agents">Configure</Link></footer>
    </aside>
  );
}
