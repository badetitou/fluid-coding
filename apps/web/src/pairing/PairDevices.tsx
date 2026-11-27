import type { PairedDevice } from '@fluid-coding/contracts';
import { deviceRows } from './model';

interface PairDevicesProps {
  devices: PairedDevice[];
  onRevoke: (id: string) => void;
}

export function PairDevices({ devices, onRevoke }: PairDevicesProps) {
  const rows = deviceRows(devices);
  return (
    <section className="pair-devices" aria-label="Paired devices">
      <h3>Paired devices</h3>
      {rows.length === 0 ? (
        <p className="pair-note">No device paired yet.</p>
      ) : (
        <ul>
          {rows.map((row) => (
            <li key={row.id}>
              <span className="pair-device-name">
                <strong>{row.label}</strong>
                <small>{row.pairedLabel}</small>
              </span>
              <button
                type="button"
                className="btn btn-small btn-danger"
                aria-label={`Revoke ${row.label}`}
                onClick={() => onRevoke(row.id)}
              >
                Revoke
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
