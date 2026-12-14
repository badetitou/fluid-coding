import { Button } from '@/components/ui/button';
import {
  Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
} from '@/components/ui/dialog';
import { PairDevices } from './PairDevices';
import { PairOfferView } from './PairOffer';
import { usePairing } from './usePairing';

interface PairDialogProps {
  onClose: () => void;
}

/** Closing only hides the dialog; the network listener keeps running until "Stop pairing". */
export function PairDialog({ onClose }: PairDialogProps) {
  const { offer, status, loading, error, now, newCode, stop, revoke } = usePairing();

  const stopAndClose = () => {
    void stop().then((ok) => {
      if (ok) onClose();
    });
  };

  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())}>
      <DialogContent
        showCloseButton={false}
        aria-busy={loading}
        className="max-h-[calc(100dvh-2rem)] w-full max-w-[min(440px,calc(100vw-2rem))] min-w-0 overflow-y-auto sm:max-w-[440px]"
      >
        <DialogHeader className="min-w-0">
          <DialogTitle>Pair other device</DialogTitle>
          <DialogDescription className="sr-only">
            Scan the QR code with your phone to open this app on it.
          </DialogDescription>
        </DialogHeader>
        {loading && !offer ? (
          <p className="m-0 text-sm text-muted-foreground" role="status">
            Starting a secure local listener...
          </p>
        ) : null}
        {error ? (
          <p
            className="m-0 rounded-md border border-destructive bg-destructive/10 px-2.5 py-2 text-sm break-words text-destructive"
            role="alert"
          >
            {error}
          </p>
        ) : null}
        {offer ? <PairOfferView offer={offer} now={now} onNewCode={newCode} /> : null}
        {status && (offer || status.devices.length > 0) ? (
          <PairDevices devices={status.devices} onRevoke={revoke} />
        ) : null}
        <DialogFooter className="min-w-0 flex-wrap [overflow-wrap:anywhere]">
          {error && !offer ? (
            <Button type="button" variant="outline" size="sm" onClick={newCode}>
              Try again
            </Button>
          ) : null}
          <Button type="button" variant="outline" size="sm" autoFocus onClick={onClose}>
            Close
          </Button>
          {status?.active ? (
            <Button type="button" variant="destructive" size="sm" onClick={stopAndClose}>
              Stop pairing
            </Button>
          ) : null}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
