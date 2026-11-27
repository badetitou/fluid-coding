import { useEffect, useRef, useState } from 'react';
import { pairingApi, RedeemError } from '../api/pairing';
import { redeemFailure, tokenFromHash } from '../pairing/redeemModel';
import '../styles/pairing.css';

/** Phone landing page: redeems the token from the URL fragment, then opens the app with the new cookie. */
export function PairPage() {
  const started = useRef(false);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    // StrictMode runs effects twice in development; the token can only be redeemed once.
    if (started.current) return;
    started.current = true;
    const token = tokenFromHash(window.location.hash);
    // Drop the token from the address bar and history before anything else can read or share it.
    window.history.replaceState(null, '', window.location.pathname);
    if (!token) {
      setFailure('This link has no pairing code. Scan the QR code on the computer again.');
      return;
    }
    pairingApi.redeem(token).then(
      // A full load so the workspace providers start with the session cookie.
      () => window.location.replace('/'),
      (error: unknown) => setFailure(redeemFailure(error instanceof RedeemError ? error.status : null)),
    );
  }, []);

  return (
    <main className="pair-landing">
      {failure ? (
        <>
          <h1>Could not pair</h1>
          <p role="alert">{failure}</p>
          <p className="pair-note">Open Pair other device on the computer, then scan the new QR code.</p>
        </>
      ) : (
        <p role="status">Pairing with your computer…</p>
      )}
    </main>
  );
}
