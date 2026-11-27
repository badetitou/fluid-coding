import { useEffect, useRef, useState } from 'react';
import { pairingApi, RedeemError } from '../api/pairing';
import { redeemFailure, tokenFromHash } from '../pairing/redeemModel';
import '../styles/pairing.css';

/** Phone landing page: redeems the token from the URL fragment, then opens the app with the new cookie. */
export function PairPage() {
  const started = useRef(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [retryable, setRetryable] = useState(false);
  const token = useRef<string | null>(null);

  const redeem = (code: string) => {
    setFailure(null);
    pairingApi.redeem(code).then(
      // A full load so the workspace providers start with the session cookie.
      () => window.location.replace('/'),
      (error: unknown) => {
        const status = error instanceof RedeemError ? error.status : null;
        // A network failure leaves the code unspent, so the same code may be tried again.
        setRetryable(status === null);
        setFailure(redeemFailure(status));
      },
    );
  };

  useEffect(() => {
    // StrictMode runs effects twice in development; the token can only be redeemed once.
    if (started.current) return;
    started.current = true;
    token.current = tokenFromHash(window.location.hash);
    // Drop the token from the address bar and history before anything else can read or share it.
    window.history.replaceState(null, '', window.location.pathname);
    if (!token.current) {
      setFailure('This link has no pairing code. Scan the QR code on the computer again.');
      return;
    }
    redeem(token.current);
  }, []);

  return (
    <main className="pair-landing">
      {failure ? (
        <>
          <h1>Could not pair</h1>
          <p role="alert">{failure}</p>
          {retryable && token.current ? (
            <button type="button" className="btn btn-small" onClick={() => token.current && redeem(token.current)}>
              Try again
            </button>
          ) : null}
          <p className="pair-note">Open Pair other device on the computer, then scan the new QR code.</p>
        </>
      ) : (
        <p role="status">Pairing with your computer…</p>
      )}
    </main>
  );
}
