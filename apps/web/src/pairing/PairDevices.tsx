import type { PairedDevice } from '@fluid-coding/contracts';
import { Button } from '@/components/ui/button';
import { deviceRows } from './model';

interface PairDevicesProps {
  devices: PairedDevice[];
  onRevoke: (id: string) => void;
}

export function PairDevices({ devices, onRevoke }: PairDevicesProps) {
  const rows = deviceRows(devices);
  return (
    <section className="grid gap-1.5" aria-label="Paired devices">
      <h3 className="m-0 text-sm font-semibold text-muted-foreground">Paired devices</h3>
      {rows.length === 0 ? (
        <p className="m-0 text-sm text-muted-foreground">No device paired yet.</p>
      ) : (
        <ul className="m-0 grid list-none gap-1.5 p-0">
          {rows.map((row) => (
            <li key={row.id} className="flex min-w-0 items-center justify-between gap-2.5">
              <span className="grid min-w-0 text-sm">
                <strong className="break-words [overflow-wrap:anywhere]">{row.label}</strong>
                <small className="break-words text-muted-foreground [overflow-wrap:anywhere]">{row.pairedLabel}</small>
              </span>
              <Button
                type="button"
                variant="destructive"
                size="xs"
                className="shrink-0"
                aria-label={`Revoke ${row.label}`}
                onClick={() => onRevoke(row.id)}
              >
                Revoke
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
