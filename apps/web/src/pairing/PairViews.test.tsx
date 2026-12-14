import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { pairingOfferSchema } from '@fluid-coding/contracts';
import fixture from '../../../../fixtures/contracts/pairing.json';
import { PairDevices } from './PairDevices';
import { PairOfferView } from './PairOffer';

const offer = pairingOfferSchema.parse(fixture.offer);
const end = Date.parse(offer.expiresAt);

describe('PairOfferView', () => {
  it('renders the QR as an image, never as inline markup', () => {
    const html = renderToStaticMarkup(<PairOfferView offer={offer} now={end - 90_000} onNewCode={() => {}} />);
    expect(html).toMatch(/<img [^>]*src="data:image\/svg\+xml/);
    expect(html).not.toContain('<svg');
    expect(html).toContain('Code valid for 1:30');
    expect(html).toContain(offer.fingerprint);
    expect(html).toContain('not trusted');
  });
  it('offers a new code once expired', () => {
    const html = renderToStaticMarkup(<PairOfferView offer={offer} now={end + 1} onNewCode={() => {}} />);
    expect(html).toContain('This code expired.');
    expect(html).toContain('>New code<');
  });
  it('wraps a long URL and fingerprint instead of forcing a wide dialog', () => {
    const html = renderToStaticMarkup(<PairOfferView offer={offer} now={end - 90_000} onNewCode={() => {}} />);
    const urlBlock = html.match(/<code[^>]*>([^<]*)<\/code>/g);
    expect(urlBlock).toHaveLength(2);
    for (const block of urlBlock ?? []) {
      expect(block).toContain('min-w-0');
      expect(block).toContain('break-words');
      expect(block).toContain('[overflow-wrap:anywhere]');
    }
    expect(html).toContain(offer.url);
    expect(html).toContain(offer.fingerprint);
    const notes = html.match(/<p class="m-0 min-w-0[^"]*">/g);
    expect(notes).toHaveLength(2);
  });
});

describe('PairDevices', () => {
  it('shows the empty state', () => {
    expect(renderToStaticMarkup(<PairDevices devices={[]} onRevoke={() => {}} />)).toContain('No device paired yet.');
  });
  it('lists devices with a labelled revoke action', () => {
    const html = renderToStaticMarkup(<PairDevices devices={fixture.status.devices} onRevoke={() => {}} />);
    expect(html).toContain('aria-label="Revoke iPhone · Safari"');
    expect(html).toContain('class="flex min-w-0 items-center justify-between gap-2.5"');
    expect(html).toContain(' shrink-0" type="button"');
  });
});
