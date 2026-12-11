import { useState, type MouseEvent } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { ChevronDown } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { cn } from '@/lib/utils';
import { HistoryRename } from './HistoryRename';
import { HistoryRowActions } from './HistoryRowActions';
import { HistoryRunCard } from './HistoryRunCard';
import { HistoryStatus } from './HistoryStatus';
import { condensedTitle, isLiveRun, issueLabelOf } from './historyModel';

interface HistoryRowProps {
  session: ChatSessionSummary;
  active: boolean;
  /** The run is still writing (the list's own flag or the open conversation's live turn). */
  beaming: boolean;
  onOpen(id: string): void;
  onRename(id: string, title: string): void;
  onDelete(id: string): void;
}

/**
 * One conversation. The line opens the chat; the trailing chevron expands the last message. A live
 * run (running or waiting for an answer) starts expanded, a settled one starts collapsed, and a run
 * that settles folds back by itself.
 */
export function HistoryRow({ session, active, beaming, onOpen, onRename, onDelete }: HistoryRowProps) {
  const live = isLiveRun(session.runState);
  const [expanded, setExpanded] = useState(live);
  const [wasLive, setWasLive] = useState(live);
  const [menuOpen, setMenuOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  if (wasLive !== live) {
    setWasLive(live);
    setExpanded(live);
  }

  const issue = issueLabelOf(session.taskKey);
  const title = condensedTitle(session.title);
  const wrapper = 'history-row chat-beam group/row grid gap-0 rounded-lg p-0';

  if (editing) {
    return (
      <div className={cn(wrapper, 'px-2')} data-active={active} data-running={beaming}>
        <HistoryRename initialTitle={session.title}
          onSubmit={(next) => { onRename(session.id, next); setEditing(false); }}
          onCancel={() => setEditing(false)} />
      </div>
    );
  }

  return (
    <Collapsible open={expanded} onOpenChange={setExpanded} className={wrapper}
      data-active={active} data-running={beaming} data-menu={menuOpen || undefined}
      onContextMenu={(event: MouseEvent) => { event.preventDefault(); setMenuOpen(true); }}>
      <div className="flex min-w-0 items-center gap-1 px-2 py-0.5">
        <button type="button" onClick={() => onOpen(session.id)} title={session.title}
          className="flex min-w-0 flex-1 items-center gap-2 bg-transparent py-1.5 text-left text-sm text-inherit outline-none focus-visible:underline">
          {issue ? <span className="shrink-0 font-mono text-xs text-muted-foreground">{issue}</span> : null}
          <span className="min-w-0 flex-1 truncate">{title}</span>
          <span className="shrink-0 font-mono text-xs text-muted-foreground">{session.agent}</span>
        </button>
        <HistoryStatus session={session} live={live} />
        <HistoryRowActions id={session.id} title={session.title} open={menuOpen} onOpenChange={setMenuOpen}
          onOpen={onOpen} onRename={() => setEditing(true)} onDelete={onDelete} />
        <CollapsibleTrigger asChild>
          <Button type="button" variant="ghost" size="icon-xs" aria-label={`${expanded ? 'Collapse' : 'Expand'} ${title}`}
            className="text-muted-foreground">
            <ChevronDown className={cn('transition-transform', expanded && 'rotate-180')} />
          </Button>
        </CollapsibleTrigger>
      </div>
      <CollapsibleContent>
        <HistoryRunCard session={session} live={live} />
      </CollapsibleContent>
    </Collapsible>
  );
}
