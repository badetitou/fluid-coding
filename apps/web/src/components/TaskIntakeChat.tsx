import { useCallback, useRef, useState } from 'react';
import type {
  ChatSession, TaskIntakeDraft, TaskIntakeMessage, TaskIntakeQuestion,
} from '@fluid-coding/contracts';
import { api } from '../api/tasks';
import { appendTurn } from '../lib/taskIntake';
import { usePendingTurnPolling } from '../hooks/usePendingTurnPolling';
import { TaskIntakeChatView } from './TaskIntakeChatView';

interface TaskIntakeChatProps {
  onDraft: (draft: TaskIntakeDraft) => void;
}

// The user explains the goal; the Fluid Agent asks follow-ups and proposes a draft. Nothing is
// created here: the draft is handed to the create form, which the user reviews and submits.
export function TaskIntakeChat({ onDraft }: TaskIntakeChatProps) {
  const [messages, setMessages] = useState<TaskIntakeMessage[]>([]);
  const [questions, setQuestions] = useState<TaskIntakeQuestion[]>([]);
  const [input, setInput] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [conversationId, setConversationId] = useState<string | null>(null);
  // The conversation the first message started: every follow-up continues it, so its turns stay together.
  const [threadId, setThreadId] = useState<string | null>(null);
  const draftHandler = useRef(onDraft);
  draftHandler.current = onDraft;

  // The form only needs the final answer; the shared hook still follows the same durable run.
  const showProgress = useCallback((_session: ChatSession) => undefined, []);
  const settle = useCallback(async (session: ChatSession) => {
    setConversationId(null);
    try {
      const reply = await api.intakeResult(session.id);
      setMessages((current) => appendTurn(current, { role: 'assistant', content: reply.reply }));
      setQuestions(reply.questions ?? []);
      if (reply.draft) draftHandler.current(reply.draft);
      // The Board form takes one issue; a proposed set is created from Home, so it is never dropped silently.
      if (reply.set) setError('The agent proposed several linked issues: create them from Home.');
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'the intake failed');
    } finally {
      setPending(false);
    }
  }, []);
  const failed = useCallback((message: string) => {
    setConversationId(null);
    setError(message);
    setPending(false);
  }, []);
  usePendingTurnPolling({
    conversationId,
    pending: pending && !!conversationId,
    onProgress: showProgress,
    onSettled: settle,
    onError: failed,
  });

  /** A question answer is the same user turn as typed text, on the same durable conversation. */
  async function send(answer?: string) {
    const content = (answer ?? input).trim();
    if (!content || pending || (answer === undefined && questions.length > 0)) return;
    const next = appendTurn(messages, { role: 'user', content });
    setMessages(next);
    if (answer === undefined) setInput('');
    setPending(true);
    setError(null);
    try {
      const started = await api.intakeTask(next, threadId ?? undefined);
      setThreadId(started.conversationId);
      setConversationId(started.conversationId);
    } catch (cause) {
      // The run never started: drop the turn we just appended so a retry cannot duplicate it.
      setMessages(messages);
      if (answer === undefined) setInput(content);
      setError(cause instanceof Error ? cause.message : 'the intake failed');
      setPending(false);
    }
  }

  return (
    <TaskIntakeChatView
      messages={messages}
      questions={questions}
      input={input}
      pending={pending}
      error={error}
      onInput={setInput}
      onSend={() => void send()}
      onAnswer={(answer) => void send(answer)}
    />
  );
}
