import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from 'react';
import { Panel } from '../components/Panel';
import { ProposalPreview } from './ProposalPreview';
import { useAssistant } from './useAssistant';
import type { TeamsController } from './useTeams';

/** Chat with the agent selected in General settings; replies may carry a team proposal. */
export function AssistantPanel({ teams }: { teams: TeamsController }) {
  const chat = useAssistant(teams.draft);
  const [text, setText] = useState('');
  const [asked, setAsked] = useState('');
  const logEnd = useRef<HTMLDivElement>(null);
  const errorRef = useRef<HTMLParagraphElement>(null);
  const { failedGoal, error } = chat;

  // Keep the newest turn in view; a failed turn returns its text to the input and is announced.
  useEffect(() => {
    logEnd.current?.scrollIntoView?.({ block: 'nearest' });
  }, [chat.transcript.length, chat.pending, chat.proposal]);
  useEffect(() => {
    if (failedGoal) setText(failedGoal);
    if (error) errorRef.current?.focus();
  }, [failedGoal, error]);

  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (!text.trim() || chat.pending) return;
    setAsked(text.trim());
    chat.send(text);
    setText('');
  };
  const onKey = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) submit();
  };

  return (
    <Panel title="Design with the assistant" subtitle="uses the agent selected in General settings">
      <div className="assistant-log" role="log" aria-live="polite" aria-label="Assistant chat">
        {chat.transcript.length === 0 && !chat.pending ? (
          <p className="settings-note">
            Describe what the project needs, for example &quot;a developer, a reviewer and a tester
            for the web app&quot;. The assistant asks questions and proposes teams you can accept or
            reject.
          </p>
        ) : null}
        {chat.transcript.map((message, index) => (
          <p key={index} className={`assistant-msg is-${message.role}`}>
            <span className="assistant-who">{message.role === 'user' ? 'You' : 'Assistant'}</span>
            {message.content}
          </p>
        ))}
        {chat.pending ? (
          <>
            <p className="assistant-msg is-user">
              <span className="assistant-who">You</span>
              {asked}
            </p>
            <p className="settings-note assistant-wait" role="status">
              Assistant is thinking…
            </p>
          </>
        ) : null}
        <div ref={logEnd} />
      </div>
      {chat.error ? (
        <p className="task-error" role="alert" tabIndex={-1} ref={errorRef}>
          {chat.error} Your message is back in the box; send it again to retry.
        </p>
      ) : null}
      {chat.proposal ? (
        <ProposalPreview
          current={teams.draft}
          proposal={chat.proposal}
          busy={teams.saving}
          onAccept={() => chat.accept(teams.apply)}
          onReject={chat.reject}
        />
      ) : null}
      <form className="assistant-form" onSubmit={submit}>
        <textarea
          className="search-input assistant-input"
          aria-label="Message to the assistant"
          rows={3}
          placeholder="Describe the team you need (Ctrl or Cmd+Enter to send)"
          value={text}
          disabled={chat.pending}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={onKey}
        />
        <button type="submit" className="btn btn-primary btn-small" disabled={!text.trim() || chat.pending}>
          {chat.pending ? 'Waiting…' : 'Send'}
        </button>
      </form>
    </Panel>
  );
}
