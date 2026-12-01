import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// Guards the shared type, radius and spacing scales: theme.css defines them,
// and the shell stylesheets may only reference them (see .stylelintrc.json).

const readCss = (path: URL): string => readFileSync(path, 'utf8');

const themeCss = readCss(new URL('./theme.css', import.meta.url));

const SHELL_STYLESHEETS: Array<[string, URL]> = [
  ['styles.css', new URL('../styles.css', import.meta.url)],
  ['styles/mobile.css', new URL('../styles/mobile.css', import.meta.url)],
  ['styles/dock-intake.css', new URL('../styles/dock-intake.css', import.meta.url)],
  ['styles/chat-beam.css', new URL('../styles/chat-beam.css', import.meta.url)],
  ['styles/now-chat-cards.css', new URL('../styles/now-chat-cards.css', import.meta.url)],
  ['styles/stage-nav.css', new URL('../styles/stage-nav.css', import.meta.url)],
  ['styles/pairing.css', new URL('../styles/pairing.css', import.meta.url)],
];

const EXPECTED_TOKENS: Record<string, string> = {
  'fs-xs': '11px',
  'fs-sm': '12px',
  'fs-md': '13px',
  'fs-lg': '15px',
  'fs-xl': '18px',
  'fs-h1': 'clamp(22px, 2.2vw, 28px)',
  'fs-display': 'clamp(32px, 5vw, 48px)',
  'lh-tight': '1.25',
  'lh-body': '1.5',
  'lh-loose': '1.65',
  'r-sm': '6px',
  'r-md': '10px',
  'r-lg': '14px',
  'r-pill': '999px',
  'sp-1': '4px',
  'sp-2': '8px',
  'sp-3': '12px',
  'sp-4': '16px',
  'sp-5': '24px',
  'sp-6': '32px',
};

const stripBlockComments = (css: string): string =>
  css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '));

const firstRootBlock = (css: string): string => {
  const stripped = stripBlockComments(css);
  const start = stripped.indexOf(':root {');
  if (start < 0) throw new Error('theme.css has no `:root {` block');
  const open = stripped.indexOf('{', start);
  const close = stripped.indexOf('}', open);
  return stripped.slice(open + 1, close);
};

const parseDeclarations = (block: string): Record<string, string> => {
  const out: Record<string, string> = {};
  for (const match of block.matchAll(/--([a-z0-9-]+)\s*:\s*([^;]+);/g)) {
    const [, name = '', value = ''] = match;
    out[name] = value.trim();
  }
  return out;
};

const FONT_SIZE_OK = /^(var\(--fs-[a-z0-9]+\)|inherit|[0-9.]+em)$/;
const FONT_SIZE_FORBIDDEN = /\b(8|9|10)px\b/;
const RADIUS_PART_OK = /^(0|50%|inherit|var\(--r(-sm|-md|-lg|-pill)?\))$/;

interface StylesheetIssues {
  fontSize: string[];
  fontShorthand: string[];
  radius: string[];
}

const auditStylesheet = (css: string): StylesheetIssues => {
  const rawLines = css.split('\n');
  const lines = stripBlockComments(css).split('\n');
  const issues: StylesheetIssues = { fontSize: [], fontShorthand: [], radius: [] };

  lines.forEach((line, index) => {
    const where = `line ${index + 1}: ${(rawLines[index] ?? '').trim()}`;
    const previousRaw = index > 0 ? (rawLines[index - 1] ?? '') : '';
    const disabled = previousRaw.includes('stylelint-disable-next-line');

    for (const match of line.matchAll(/font-size:\s*([^;{}]+)/g)) {
      const value = (match[1] ?? '').trim();
      if (disabled) continue;
      if (!FONT_SIZE_OK.test(value) || FONT_SIZE_FORBIDDEN.test(value)) issues.fontSize.push(where);
    }

    for (const match of line.matchAll(/\bfont:\s*([^;{}]+)/g)) {
      const value = (match[1] ?? '').trim();
      if (disabled) continue;
      const withoutLineHeight = value.replace(/\/\s*[0-9.]+(px|em|rem)?/g, '');
      if (/\d+(\.\d+)?px/.test(withoutLineHeight) || FONT_SIZE_FORBIDDEN.test(value)) {
        issues.fontShorthand.push(where);
      }
    }

    for (const match of line.matchAll(/(border(?:-[a-z]+){0,2}-radius):\s*([^;{}]+)/g)) {
      const parts = (match[2] ?? '').trim().split(/\s+/);
      if (!parts.every((part) => RADIUS_PART_OK.test(part))) issues.radius.push(where);
    }
  });

  return issues;
};

// Colour literals are allowed only in theme.css. The shorthands (background,
// border, box-shadow) escape the stylelint colour rule, so this guard checks
// them directly after stripping comments and the first `:root` block of styles.css.
const withoutFirstRoot = (css: string): string => {
  const stripped = stripBlockComments(css);
  const start = stripped.indexOf(':root {');
  if (start < 0) return stripped;
  const close = stripped.indexOf('}', start);
  return stripped.slice(0, start) + stripped.slice(close + 1);
};

const HEX_LITERAL = /#[0-9a-fA-F]{3,8}\b/;
const RGB_LITERAL = /rgba?\(/;

describe('shell stylesheets carry no colour literals', () => {
  it.each(SHELL_STYLESHEETS)('%s uses theme tokens only', (_name, url) => {
    const css = withoutFirstRoot(readCss(url));
    expect(css.match(HEX_LITERAL), 'no hex colour outside theme.css').toBeNull();
    expect(css.match(RGB_LITERAL), 'no rgb() colour outside theme.css').toBeNull();
  });
});

describe('shared scales in theme.css', () => {
  it('defines every type, radius and spacing token with the agreed value', () => {
    const declared = parseDeclarations(firstRootBlock(themeCss));
    for (const [name, value] of Object.entries(EXPECTED_TOKENS)) {
      expect(declared[name], `--${name}`).toBe(value);
    }
  });
});

describe('shell stylesheets use the scales', () => {
  it.each(SHELL_STYLESHEETS)('%s only sets font-size and font through tokens', (_name, url) => {
    const issues = auditStylesheet(readCss(url));
    expect(issues.fontSize, 'font-size values must be var(--fs-*) or em').toEqual([]);
    expect(issues.fontShorthand, 'font shorthand sizes must be var(--fs-*)').toEqual([]);
  });

  it.each(SHELL_STYLESHEETS)('%s never uses 8, 9 or 10px text', (_name, url) => {
    const offending = [...stripBlockComments(readCss(url)).matchAll(/\bfont(?:-size)?:\s*([^;{}]+)/g)]
      .map((match) => (match[1] ?? '').trim())
      .filter((value) => FONT_SIZE_FORBIDDEN.test(value));
    expect(offending, 'no text under 12px').toEqual([]);
  });

  it.each(SHELL_STYLESHEETS)('%s only sets border-radius through tokens', (_name, url) => {
    const issues = auditStylesheet(readCss(url));
    expect(issues.radius, 'border radius must be var(--r-*), var(--r), 0 or 50%').toEqual([]);
  });
});

// Interface text uses the sans stack; code, paths and ids use the mono stack.
// Both are reached only through the --font-ui and --font-code aliases.
describe('font families go through --font-ui and --font-code', () => {
  it('theme.css aliases the sans and mono stacks', () => {
    const declared = parseDeclarations(firstRootBlock(themeCss));
    expect(declared['font-ui'], '--font-ui').toBe('var(--sans)');
    expect(declared['font-code'], '--font-code').toBe('var(--mono)');
  });

  const withoutBodyRule = (css: string): string =>
    withoutFirstRoot(css).replace(/(^|\n)body \{[^}]*\}/, '$1');

  it.each(SHELL_STYLESHEETS)('%s references the stacks only through the aliases', (_name, url) => {
    const css = withoutBodyRule(readCss(url));
    expect(css.match(/var\(--(mono|sans)\b/g), 'no direct var(--mono) or var(--sans)').toBeNull();
  });
});

// Each rule as [selector, body], with comments removed.
const cssRules = (css: string): Array<[string, string]> =>
  [...stripBlockComments(css).matchAll(/([^{}]*)\{([^{}]*)\}/g)].map((match) => [
    (match[1] ?? '').split(';').pop()?.trim() ?? '',
    match[2] ?? '',
  ]);

const TABLE_HEADER_SELECTORS = /\.data-table th\b|\.budget-head\b/;

describe('labels are sentence case without tracking', () => {
  it.each(SHELL_STYLESHEETS)('%s has no uppercase or positive tracking outside table headers', (_name, url) => {
    const offending = cssRules(readCss(url))
      .filter(([selector]) => !TABLE_HEADER_SELECTORS.test(selector))
      .filter(([, body]) => {
        if (/text-transform:\s*uppercase/.test(body)) return true;
        return [...body.matchAll(/letter-spacing:\s*(\.?\d[\d.]*)/g)].some(
          (match) => parseFloat(match[1] ?? '0') > 0,
        );
      })
      .map(([selector]) => selector);
    expect(offending, 'uppercase or positive letter-spacing selectors').toEqual([]);
  });

  it.each(SHELL_STYLESHEETS)('%s never capitalises filter buttons', (_name, url) => {
    const offending = cssRules(readCss(url))
      .filter(([selector]) => /\.filter-btn\b/.test(selector))
      .filter(([, body]) => /text-transform:\s*capitalize/.test(body))
      .map(([selector]) => selector);
    expect(offending).toEqual([]);
  });
});
