import type { PairingOffer } from '@fluid-coding/contracts';
import { countdown, qrDataUrl } from './model';

interface PairOfferProps {
  offer: PairingOffer;
  now: number;
  onNewCode: () => void;
}

/** QR, URL, certificate fingerprint and live countdown for the current one-time code. */
export function PairOfferView({ offer, now, onNewCode }: PairOfferProps) {
  const left = countdown(offer.expiresAt, now);
  return (
    <div className="pair-offer">
      <div className={`pair-qr${left.expired ? ' is-expired' : ''}`}>
        <img src={qrDataUrl(offer.qrSvg)} alt={`QR code to open ${offer.address} on your phone`} width={200} height={200} />
        {left.expired ? (
          <button type="button" className="btn btn-small btn-primary pair-qr-renew" onClick={onNewCode}>
            New code
          </button>
        ) : null}
      </div>
      <p className="pair-timer" role="timer" aria-live="off">
        {left.expired ? 'This code expired.' : `Code valid for ${left.label}`}
        {left.expired ? null : (
          <button type="button" className="pair-link" onClick={onNewCode}>
            New code
          </button>
        )}
      </p>
      <p className="pair-note">Scan with your phone camera, or open this address on the same Wi-Fi:</p>
      <code className="pair-url">{offer.url}</code>
      <p className="pair-note">
        The phone will warn that the connection is not trusted: the certificate is generated on this computer and signed
        by nobody else. Accept it only if the fingerprint shown on the phone matches:
      </p>
      <code className="pair-url">{offer.fingerprint}</code>
    </div>
  );
}
