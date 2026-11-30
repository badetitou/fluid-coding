import { describe, expect, it } from 'vitest';
import { pairingOfferSchema, pairingStatusSchema } from '@fluid-coding/contracts';
import fixture from '../../../../fixtures/contracts/pairing.json';
import { pairingApi } from './pairing';

describe('pairingApi', () => {
  it('the contract fixtures parse', () => {
    expect(pairingOfferSchema.parse(fixture.offer).address).toBe('192.168.1.24:4301');
    expect(pairingStatusSchema.parse(fixture.status).devices).toHaveLength(1);
  });
  it('mock mode reports idle and refuses to start', async () => {
    expect((await pairingApi.status()).active).toBe(false);
    await expect(pairingApi.start()).rejects.toThrow(/demo mode/);
  });
});
