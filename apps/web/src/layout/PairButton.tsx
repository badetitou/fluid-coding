import { useState } from 'react';
import type { ApiMode } from '../api/client';
import { PairDialog } from '../pairing/PairDialog';
import { isLoopbackHost } from '../pairing/redeemModel';
import { Button } from '@/components/ui/button';

interface PairButtonProps {
  mode: ApiMode;
}

/** Bottom-right status bar action; pairing needs fluid-server, so demo mode shows it disabled. */
export function PairButton({ mode }: PairButtonProps) {
  const [open, setOpen] = useState(false);
  const demo = mode === 'mock';
  // A paired phone reaches this same shell, but pairing is managed from the computer only.
  if (typeof window !== 'undefined' && !isLoopbackHost(window.location.hostname)) return null;
  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="xs"
        className="ml-auto font-normal text-muted-foreground"
        disabled={demo}
        onClick={() => setOpen(true)}
        title={demo ? 'Pairing needs the server (not available in demo mode)' : 'Show a QR code to open this app on your phone'}
      >
        Pair other device
      </Button>
      {open ? <PairDialog onClose={() => setOpen(false)} /> : null}
    </>
  );
}
