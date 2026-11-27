import { z } from 'zod';

// Mirrors POST /api/pair/start, GET /api/pair/status and POST /api/pair/stop
// (crates/fluid-server/src/pairing). The one-time token only ever appears inside `url`, in the
// fragment, and inside the QR code; it is never a separate field.
export const pairingOfferSchema = z.object({
  /** HTTPS URL on the local network, `https://<lan-ip>:<port>/pair#<one-time token>`. */
  url: z.string().url(),
  /** Inline SVG of the QR code that encodes `url`. */
  qrSvg: z.string().startsWith('<svg'),
  /** `<lan-ip>:<port>` the phone connects to. */
  address: z.string().min(1),
  /** When the one-time token stops working (RFC 3339, UTC). */
  expiresAt: z.string().min(1),
  /** SHA-256 of the self-signed certificate, hex with colons, to compare on the phone's warning. */
  fingerprint: z.string().min(1),
});
export type PairingOffer = z.infer<typeof pairingOfferSchema>;

export const pairedDeviceSchema = z.object({
  id: z.string().min(1),
  /** Short label from the device's User-Agent, for the list only. */
  label: z.string(),
  pairedAt: z.string().min(1),
});
export type PairedDevice = z.infer<typeof pairedDeviceSchema>;

export const pairingStatusSchema = z.object({
  /** True while the network listener is up. */
  active: z.boolean(),
  address: z.string().nullable(),
  devices: z.array(pairedDeviceSchema),
});
export type PairingStatus = z.infer<typeof pairingStatusSchema>;
