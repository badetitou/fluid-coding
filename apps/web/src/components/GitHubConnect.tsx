import { useEffect, useRef, useState } from 'react';
import type { ForgeAccountResponse, ForgeKind, GitHubDeviceStart } from '@fluid-coding/contracts';
import { forgeApi } from '../api/forge';
import { oauthAccount, nextPollDelay } from '../lib/githubConnect';

type Phase =
  | { status: 'idle' }
  | { status: 'starting' }
  | { status: 'waiting'; start: GitHubDeviceStart }
  | { status: 'connected'; account: ForgeAccountResponse }
  | { status: 'error'; message: string };

interface GitHubConnectProps {
  kind: ForgeKind;
  onConnected: () => void;
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : 'GitHub sign-in failed';
}

/** Connects GitHub with the device flow: the user approves a code on github.com, nothing to paste. */
export function GitHubConnect({ kind, onConnected }: GitHubConnectProps) {
  const label = labels[kind];
  const [phase, setPhase] = useState<Phase>({ status: 'idle' });
  const timer = useRef<number | null>(null);

  useEffect(() => {
    let active = true;
    forgeApi
      .accounts()
      .then((accounts) => {
        const account = oauthAccount(accounts, kind);
        if (active && account) setPhase({ status: 'connected', account });
      })
      .catch(() => undefined);
    return () => {
      active = false;
      if (timer.current !== null) window.clearTimeout(timer.current);
    };
  }, [kind]);

  const poll = (start: GitHubDeviceStart, delay: number) => {
    timer.current = window.setTimeout(() => {
      forgeApi
        .pollDevice(kind, start.id)
        .then((result) => {
          if (result.status === 'pending') {
            poll(start, nextPollDelay(result.interval));
          } else if (result.status === 'done' && result.account) {
            setPhase({ status: 'connected', account: result.account });
            onConnected();
          } else if (result.status === 'denied') {
            setPhase({ status: 'error', message: `Sign-in was refused on ${label}.` });
          } else {
            setPhase({ status: 'error', message: 'The code expired. Start again.' });
          }
        })
        .catch((error: unknown) => setPhase({ status: 'error', message: errorText(error) }));
    }, delay);
  };

  const connect = () => {
    setPhase({ status: 'starting' });
    forgeApi
      .startDevice(kind)
      .then((start) => {
        setPhase({ status: 'waiting', start });
        poll(start, nextPollDelay(start.interval));
      })
      .catch((error: unknown) => setPhase({ status: 'error', message: errorText(error) }));
  };

  if (phase.status === 'connected') {
    return <span className="pill">{label} connected as {phase.account.username}</span>;
  }
  if (phase.status === 'waiting') {
    return (
      <div className="github-connect" role="status">
        <span>
          Enter <code>{phase.start.userCode}</code> on {label}
        </span>
        <a className="btn btn-small" href={phase.start.verificationUri} target="_blank" rel="noreferrer">
          Open {label}
        </a>
        <span className="muted">Waiting for approval…</span>
      </div>
    );
  }
  return (
    <div className="github-connect">
      {phase.status === 'error' ? <span className="task-error">{phase.message}</span> : null}
      <button
        type="button"
        className="btn btn-small"
        onClick={connect}
        disabled={phase.status === 'starting'}
      >
        Connect {label}
      </button>
    </div>
  );
}

const labels: Record<ForgeKind, string> = { github: 'GitHub', gitlab: 'GitLab' };
