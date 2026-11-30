import { useRef } from 'react';
import '../styles/pairing.css';
import { PairDevices } from './PairDevices';
import { PairOfferView } from './PairOffer';
import { useDialogFocus } from './useDialogFocus';
import { usePairing } from './usePairing';

interface PairDialogProps {
  onClose: () => void;
}

/** Closing only hides the dialog; the network listener keeps running until "Stop pairing". */
export function PairDialog({ onClose }: PairDialogProps) {
  const root = useRef<HTMLDivElement>(null);
  const { offer, status, loading, error, now, newCode, stop, revoke } = usePairing();
  useDialogFocus(root, onClose);

  const stopAndClose = () => {
    void stop().then((ok) => {
      if (ok) onClose();
    });
  };

  return (
    <div className="confirm-backdrop pair-backdrop" onClick={onClose}>
      <div
        ref={root}
        className="confirm-dialog pair-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="pair-title"
        aria-busy={loading}
        onClick={(event) => event.stopPropagation()}
      >
        <h2 id="pair-title">Pair other device</h2>
        {loading && !offer ? <p className="pair-note" role="status">Starting a secure local listener...</p> : null}
        {error ? (
          <p className="pair-error" role="alert">
            {error}
          </p>
        ) : null}
        {offer ? <PairOfferView offer={offer} now={now} onNewCode={newCode} /> : null}
        {status && (offer || status.devices.length > 0) ? (
          <PairDevices devices={status.devices} onRevoke={revoke} />
        ) : null}
        <div className="confirm-actions">
          {error && !offer ? (
            <button type="button" className="btn btn-small" onClick={newCode}>
              Try again
            </button>
          ) : null}
          <button type="button" className="btn btn-small" autoFocus onClick={onClose}>
            Close
          </button>
          {status?.active ? (
            <button type="button" className="btn btn-small btn-danger" onClick={stopAndClose}>
              Stop pairing
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
