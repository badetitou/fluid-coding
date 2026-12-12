import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { WEB_PALETTES } from './palettes';

// WCAG 2.x contrast for every theme in theme.css. Text tokens must reach AA
// (4.5:1) on both the page and the panel background; --on-accent must reach
// AA on the teal accent that carries it.

const themeCss = readFileSync(new URL('./theme.css', import.meta.url), 'utf8');

type Palette = Record<string, string>;

const BLOCK = /\[data-theme='([^']+)'\],\s*\[data-preview='[^']+'\]\s*\{([^}]*)\}/g;

const parseBlock = (body: string): Palette => {
  const out: Palette = {};
  for (const match of body.matchAll(/--([a-z0-9-]+):\s*(#[0-9a-fA-F]{6})\b/g)) {
    const [, name = '', value = ''] = match;
    out[name] = value.toLowerCase();
  }
  return out;
};

const themes: Record<string, Palette> = {};
for (const match of themeCss.matchAll(BLOCK)) {
  const [, id = '', body = ''] = match;
  const key = id in themes ? `${id}-light` : id;
  themes[key] = parseBlock(body);
}

const channel = (hex: string, offset: number): number => {
  const value = parseInt(hex.slice(offset, offset + 2), 16) / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
};

const luminance = (hex: string): number =>
  0.2126 * channel(hex, 1) + 0.7152 * channel(hex, 3) + 0.0722 * channel(hex, 5);

const contrast = (a: string, b: string): number => {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (light + 0.05) / (dark + 0.05);
};

const TEXT_TOKENS = ['ink', 'ink-2', 'ink-3', 'teal', 'amber', 'red', 'green', 'violet'];
// bg-2 is the status bar surface that carries the ambient rail (ink, ink-2, amber, ink-3 text).
const SURFACES = ['bg', 'panel', 'bg-2'];

const cases = Object.keys(themes).flatMap((theme) =>
  TEXT_TOKENS.flatMap((token) => SURFACES.map((surface) => [theme, token, surface] as const)),
);

describe('theme text contrast (WCAG AA, 4.5:1)', () => {
  it('parses every theme block', () => {
    expect(Object.keys(themes).sort()).toEqual(
      [
        'badetitou-dark',
        'badetitou-light',
        'fluid-dark',
        'high-contrast',
        'high-contrast-light',
        'solarized-dark',
        'solarized-light',
      ].sort(),
    );
  });

  it.each(cases)('%s: --%s on --%s reaches 4.5:1', (theme, token, surface) => {
    const palette = themes[theme] ?? {};
    const fg = palette[token];
    const bg = palette[surface];
    expect(fg, `--${token} in ${theme}`).toBeDefined();
    expect(bg, `--${surface} in ${theme}`).toBeDefined();
    const ratio = contrast(fg ?? '#000000', bg ?? '#ffffff');
    expect(ratio, `${theme} --${token} on --${surface} (${bg}) is ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5);
  });

  it.each(Object.keys(themes))('%s: --on-accent reaches 4.5:1 on --teal', (theme) => {
    const palette = themes[theme] ?? {};
    const ratio = contrast(palette['on-accent'] ?? '#000000', palette.teal ?? '#ffffff');
    expect(ratio, `${theme} --on-accent on --teal is ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5);
  });
});

describe('palettes.ts mirrors theme.css accents', () => {
  // The six themes whose palette is a single block; high-contrast-light is the media-query variant.
  const sixThemes = ['fluid-dark', 'badetitou-light', 'badetitou-dark', 'solarized-light', 'solarized-dark', 'high-contrast'];

  it.each(sixThemes)('%s accents match WEB_PALETTES', (theme) => {
    const palette = themes[theme] ?? {};
    const web = WEB_PALETTES[theme as keyof typeof WEB_PALETTES];
    expect({
      teal: web.teal.toLowerCase(),
      amber: web.amber.toLowerCase(),
      red: web.red.toLowerCase(),
      green: web.green.toLowerCase(),
      violet: web.violet.toLowerCase(),
    }).toEqual({
      teal: palette.teal,
      amber: palette.amber,
      red: palette.red,
      green: palette.green,
      violet: palette.violet,
    });
  });
});
