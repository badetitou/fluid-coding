import { renderToStaticMarkup } from 'react-dom/server';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { HEALTH_OPEN_KEY, type HealthStorage } from '../../pages/now/healthPref';
import { ModelHealthCard } from './ModelHealthCard';

type Warnings = Now['warnings'];

function storageWith(value: string | null): HealthStorage {
  return {
    getItem: (key) => (key === HEALTH_OPEN_KEY ? value : null),
    setItem: () => undefined,
  };
}

function render(warnings: Warnings, storage: HealthStorage = storageWith(null)): string {
  return renderToStaticMarkup(<ModelHealthCard warnings={warnings} storage={storage} />);
}

const none: Warnings = { count: 0, items: [] };

describe('ModelHealthCard', () => {
  it('is collapsed by default, with no open attribute', () => {
    const html = render(none);
    expect(html).toContain('<details class="panel now-health"');
    expect(html).not.toMatch(/<details[^>]* open/);
    expect(html).toContain('Model health');
  });

  it('is open when the stored preference is "1"', () => {
    const html = render(none, storageWith('1'));
    expect(html).toMatch(/<details[^>]* open/);
  });

  it('uses the singular noun for one warning and the plural otherwise', () => {
    expect(render({ count: 1, items: ["unknown task status 'parked'"] })).toContain(
      'cycle analysis not available yet · 1 warning',
    );
    expect(render({ count: 2, items: ['a', 'b'] })).toContain(
      'cycle analysis not available yet · 2 warnings',
    );
    expect(render(none)).toContain('cycle analysis not available yet · 0 warnings');
  });

  it('states that cycle analysis is deferred', () => {
    const html = render(none);
    expect(html).toContain('<p class="now-health-note">cycle analysis not available yet</p>');
  });

  it('lists warnings in amber and adds "+N more" beyond the capped items', () => {
    const html = render({
      count: 7,
      items: ['w0', 'w1', 'w2', 'w3', 'w4'],
    });
    expect(html).toContain('class="now-warning"');
    expect(html).toContain('w4');
    expect(html).toContain('+2 more');
  });

  it('renders correctly when storage throws', () => {
    const broken: HealthStorage = {
      getItem: () => {
        throw new Error('denied');
      },
      setItem: () => {
        throw new Error('denied');
      },
    };
    const html = render(none, broken);
    expect(html).toContain('Model health');
    expect(html).not.toMatch(/<details[^>]* open/);
  });
});
