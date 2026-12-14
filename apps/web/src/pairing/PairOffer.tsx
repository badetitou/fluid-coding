import type { PairingOffer } from '@fluid-coding/contracts';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { countdown, qrDataUrl } from './model';

interface PairOfferProps {
  offer: PairingOffer;
  now: number;
  onNewCode: () => void;
}

const note = 'm-0 min-w-0 self-stretch text-sm text-muted-foreground [overflow-wrap:anywhere]';
const url =
  'min-w-0 self-stretch rounded-md border border-line-soft bg-background px-2 py-1.5 font-mono text-sm break-words [overflow-wrap:anywhere] select-all';

/** QR, URL, certificate fingerprint and live countdown for the current one-time code. */
export function PairOfferView({ offer, now, onNewCode }: PairOfferProps) {
  const left = countdown(offer.expiresAt, now);
  return (
    <div className="grid w-full min-w-0 justify-items-center gap-2">
      <div className="relative size-[200px] max-w-full rounded-md bg-[var(--qr-bg)] p-1.5">
        <img
          className={cn('block size-full transition-opacity', left.expired && 'opacity-10')}
          src={qrDataUrl(offer.qrSvg)}
          alt={`QR code to open ${offer.address} on your phone`}
          width={200}
          height={200}
        />
        {left.expired ? (
          <Button
            type="button"
            size="sm"
            className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2"
            onClick={onNewCode}
          >
            New code
          </Button>
        ) : null}
      </div>
      <p className="m-0 flex min-w-0 flex-wrap items-center justify-center gap-2 text-sm text-muted-foreground tabular-nums" role="timer" aria-live="off">
        {left.expired ? 'This code expired.' : `Code valid for ${left.label}`}
        {left.expired ? null : (
          <Button type="button" variant="link" size="xs" className="h-auto p-0" onClick={onNewCode}>
            New code
          </Button>
        )}
      </p>
      <p className={note}>Scan with your phone camera, or open this address on the same Wi-Fi:</p>
      <code className={url}>{offer.url}</code>
      <p className={note}>
        The phone will warn that the connection is not trusted: the certificate is generated on this computer and signed
        by nobody else. Accept it only if the fingerprint shown on the phone matches:
      </p>
      <code className={url}>{offer.fingerprint}</code>
    </div>
  );
}
