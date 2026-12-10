import { useEffect, useRef, useState } from 'react';
import type { ForgeAccountResponse, ForgeKind, GitHubDeviceStart } from '@fluid-coding/contracts';
import { ExternalLink, LoaderCircle } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Pill } from './Pill';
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
    return <Pill tone="good" dot>{label} connected as {phase.account.username}</Pill>;
  }
  if (phase.status === 'waiting') {
    return (
      <div className="flex flex-wrap items-center gap-2" role="status">
        <span>
          Enter <code className="rounded-sm bg-muted px-1.5 py-0.5 font-mono">{phase.start.userCode}</code> on {label}
        </span>
        <Button asChild variant="outline" size="sm">
          <a href={phase.start.verificationUri} target="_blank" rel="noreferrer">
            Open {label}
            <ExternalLink aria-hidden="true" />
          </a>
        </Button>
        <span className="inline-flex items-center gap-1.5 text-muted-foreground">
          <LoaderCircle className="size-3.5 animate-spin motion-reduce:animate-none" aria-hidden="true" />
          Waiting for approval…
        </span>
      </div>
    );
  }
  return (
    <div className="flex flex-wrap items-center gap-2">
      {phase.status === 'error' ? (
        <span
          role="alert"
          className="rounded-md border border-destructive/45 bg-destructive/15 px-3 py-2 text-sm text-destructive [overflow-wrap:anywhere]"
        >
          {phase.message}
        </span>
      ) : null}
      <Button type="button" variant="outline" size="sm" onClick={connect} disabled={phase.status === 'starting'}>
        {phase.status === 'starting' ? <LoaderCircle className="animate-spin motion-reduce:animate-none" aria-hidden="true" /> : null}
        Connect {label}
      </Button>
    </div>
  );
}

const labels: Record<ForgeKind, string> = { github: 'GitHub', gitlab: 'GitLab' };
