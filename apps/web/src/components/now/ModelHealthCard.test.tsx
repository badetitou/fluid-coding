import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockNow } from '../../mock/now';
import { HEALTH_OPEN_KEY, type HealthStorage } from '../../pages/now/healthPref';
import { ModelHealthCard } from './ModelHealthCard';

type Warnings = Now['warnings'];
type Health = Now['modelHealth'];
type FullHealth = NonNullable<Health>;

const health = mockNow.modelHealth as FullHealth;
const none: Warnings = { count: 0, items: [] };

function storageWith(value: string | null): HealthStorage {
  return {
    getItem: (key) => (key === HEALTH_OPEN_KEY ? value : null),
    setItem: () => undefined,
  };
}

function render(
  warnings: Warnings = none,
  value: Health = health,
  error: string | null = null,
  storage: HealthStorage = storageWith(null),
): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <ModelHealthCard warnings={warnings} health={value} error={error} storage={storage} />
    </MemoryRouter>,
  );
}

describe('ModelHealthCard', () => {
  it('is collapsed by default, with no open attribute', () => {
    const html = render();
    expect(html).toContain('<details class="panel now-health"');
    expect(html).not.toMatch(/<details[^>]* open/);
    expect(html).toContain('Model health');
  });

  it('is open when the stored preference is "1"', () => {
    expect(render(none, health, null, storageWith('1'))).toMatch(/<details[^>]* open/);
  });

  it('shows the real server counts instead of a deferred-analysis note', () => {
    const html = render(mockNow.warnings);
    expect(html).toContain('0 cycles · 2 impacted cells · 1 warning');
    expect(html).not.toContain('cycle analysis not available yet');
  });

  it('uses singular nouns for one of each count', () => {
    const one: FullHealth = {
      ...health,
      cycles: { count: 1, items: [{ entities: ['a', 'b'] }] },
      impactedCells: { count: 1, items: [{ id: 'crates:index', distance: 1 }] },
      warnings: { count: 1, items: ['analysis warning'] },
    };
    expect(render({ count: 1, items: ['w'] }, one)).toContain(
      '1 cycle · 1 impacted cell · 2 warnings',
    );
  });

  it('lists cycles by readable name, impacted cells and engine warnings', () => {
    const html = render(
      none,
      {
        ...health,
        cycles: {
          count: 1,
          items: [{ entities: ['app::src/Loop.java#Loop#ping', 'app::src/Loop.java#Loop#pong'] }],
        },
        warnings: { count: 1, items: ['propagation: upstream failed'] },
      },
    );
    expect(html).toContain('ping → pong');
    expect(html).toContain('matched by name');
    expect(html).toContain('crates:index · distance 1');
    expect(html).toContain('propagation: upstream failed');
    expect(html).toContain('Full analysis');
  });

  it('states that the analysis source failed instead of guessing counts', () => {
    const html = render(none, null, 'analysis task failed');
    expect(html).toContain('model analysis unavailable');
    expect(html).toContain('analysis task failed');
    expect(html).toContain('indexing &amp; task warnings');
  });

  it('lists warnings in amber and adds "+N more" beyond the capped items', () => {
    const html = render({ count: 7, items: ['w0', 'w1', 'w2', 'w3', 'w4'] });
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
    const html = render(none, health, null, broken);
    expect(html).toContain('Model health');
    expect(html).not.toMatch(/<details[^>]* open/);
  });
});
