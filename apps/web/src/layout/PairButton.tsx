import type { ApiMode } from '../api/client';
import '../styles/pairing.css';

interface PairButtonProps {
  mode: ApiMode;
}

/** Bottom-right status bar action; pairing needs fluid-server, so demo mode shows it disabled. */
export function PairButton({ mode }: PairButtonProps) {
  const demo = mode === 'mock';
  return (
    <button
      type="button"
      className="pair-button"
      disabled={demo}
      title={demo ? 'Pairing needs fluid-server (not available in demo mode)' : 'Show a QR code to open this app on your phone'}
    >
      Pair other device
    </button>
  );
}
