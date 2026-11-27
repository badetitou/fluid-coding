import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { pairingOfferSchema, pairingStatusSchema } from './pairing';

const fixture = JSON.parse(
  readFileSync(
    resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/pairing.json'),
    'utf8',
  ),
) as { offer: unknown; status: unknown; idle: unknown };

describe('pairing contracts', () => {
  it('parses the offer fixture; the token is only in the url fragment', () => {
    const offer = pairingOfferSchema.parse(fixture.offer);
    expect(new URL(offer.url).hash.length).toBeGreaterThan(20);
    expect(new URL(offer.url).search).toBe('');
  });

  it('parses an active status with a device and an idle one', () => {
    expect(pairingStatusSchema.parse(fixture.status).devices).toHaveLength(1);
    expect(pairingStatusSchema.parse(fixture.idle).address).toBeNull();
  });

  it('rejects a qr payload that is not svg markup', () => {
    const offer = fixture.offer as Record<string, unknown>;
    expect(pairingOfferSchema.safeParse({ ...offer, qrSvg: 'data:image/png' }).success).toBe(false);
  });
});
