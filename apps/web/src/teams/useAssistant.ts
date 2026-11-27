import { useCallback, useRef, useState } from 'react';
import type { AssistantMessage, Team } from '@fluid-coding/contracts';
import { teamsAssistantApi } from '../api/teams';
import { errorMessage } from '../lib/agentWorkbench';
import { buildRequest } from './assistantModel';

export interface AssistantController {
  transcript: AssistantMessage[];
  proposal: Team[] | null;
  pending: boolean;
  error: string | null;
  /** The goal that failed, so the user can resend without retyping. */
  failedGoal: string | null;
  send(goal: string): void;
  reject(): void;
  accept(apply: (next: Team[]) => Promise<boolean>): void;
}

/** Chat state for the Teams assistant. Nothing is saved here: acceptance goes through `apply`. */
export function useAssistant(current: Team[]): AssistantController {
  const [transcript, setTranscript] = useState<AssistantMessage[]>([]);
  const [proposal, setProposal] = useState<Team[] | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [failedGoal, setFailedGoal] = useState<string | null>(null);
  const latest = useRef(current);
  latest.current = current;

  const send = useCallback(
    (goal: string) => {
      const text = goal.trim();
      if (!text || pending) return;
      const request = buildRequest(transcript, text, latest.current);
      setPending(true);
      setError(null);
      setFailedGoal(null);
      teamsAssistantApi
        .ask(request)
        .then((answer) => {
          setTranscript([...request.messages, { role: 'assistant', content: answer.reply }]);
          // A plain reply keeps an earlier proposal on screen; a new proposal replaces it.
          if (answer.proposal) setProposal(answer.proposal.teams);
        })
        .catch((cause: unknown) => {
          setError(errorMessage(cause));
          setFailedGoal(text);
        })
        .finally(() => setPending(false));
    },
    [pending, transcript],
  );

  const reject = useCallback(() => setProposal(null), []);
  const accept = useCallback(
    (apply: (next: Team[]) => Promise<boolean>) => {
      if (!proposal) return;
      void apply(proposal).then((ok) => {
        if (ok) setProposal(null);
      });
    },
    [proposal],
  );

  return { transcript, proposal, pending, error, failedGoal, send, reject, accept };
}
