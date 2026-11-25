import { DEFAULT_SERIES, type ThemeTokens } from '@fluid-coding/contracts';

// Exact token values from fluid (read-only reference):
// - badetitou: apps/frontend/src/shared/theme/badetitou.ts
// - solarized / high contrast: apps/frontend/src/entities/plugin/builtinThemes.ts
// fluid-dark preserves the original fluid-coding shell palette.

const BRAND = { green: '#86efac', blue: '#3b82f6', purple: '#9333ea' } as const;
const BADETITOU_GRADIENT: [string, string, string] = [BRAND.green, BRAND.blue, BRAND.purple];
const SOLARIZED_GRADIENT: [string, string, string] = ['#b58900', '#cb4b16', '#d33682'];
const SOLARIZED_SERIES = [
  '#268bd2',
  '#859900',
  '#d33682',
  '#b58900',
  '#2aa198',
  '#cb4b16',
  '#6c71c4',
  '#dc322f',
];
const CONTRAST_LIGHT_SERIES = [
  '#0033cc',
  '#cc0000',
  '#007a00',
  '#7a00cc',
  '#cc6600',
  '#000000',
];
const CONTRAST_DARK_SERIES = [
  '#ffe94d',
  '#7fd4ff',
  '#ff7f7f',
  '#7fff7f',
  '#d49fff',
  '#ffffff',
];

export const FLUID_DARK_TOKENS = {
  primary: '#2dd4bf',
  surface: '#0e1723',
  surfaceCard: '#121d2b',
  surfaceElevated: '#172436',
  border: '#26374d',
  borderSubtle: '#1d2b3d',
  ink: '#e7eef8',
  inkSecondary: '#adbdcf',
  inkMuted: '#7d90a8',
  link: '#2dd4bf',
  selected: '#1c2b3f',
  surfaceInset: '#0a1018',
  gradient: ['#34d399', '#2dd4bf', '#a78bfa'],
  series: DEFAULT_SERIES,
  radius: 10,
  status: { success: '#34d399', warning: '#fbbf24', error: '#f87171', info: '#7dd3fc' },
} satisfies ThemeTokens;

export const BADETITOU_LIGHT_TOKENS = {
  primary: BRAND.blue,
  surface: '#ffffff',
  surfaceCard: '#f9fafb',
  surfaceElevated: '#ffffff',
  border: '#d1d5db',
  borderSubtle: '#e5e7eb',
  ink: '#111827',
  inkSecondary: '#374151',
  inkMuted: '#6b7280',
  link: '#1d4ed8',
  selected: '#f3f4f6',
  surfaceInset: '#f9fafb',
  gradient: BADETITOU_GRADIENT,
} satisfies ThemeTokens;

export const BADETITOU_DARK_TOKENS = {
  primary: BRAND.blue,
  surface: '#111827',
  // gray-800 at 60% over gray-900, flattened as fluid does for antd.
  surfaceCard: '#19222f',
  surfaceElevated: '#1f2937',
  border: '#374151',
  borderSubtle: '#1f2937',
  ink: '#f3f4f6',
  inkSecondary: '#d1d5db',
  inkMuted: '#9ca3af',
  link: '#93c5fd',
  selected: '#1f2937',
  surfaceInset: '#0b1220',
  gradient: BADETITOU_GRADIENT,
} satisfies ThemeTokens;

export const SOLARIZED_LIGHT_TOKENS = {
  primary: '#268bd2',
  surface: '#fdf6e3',
  surfaceCard: '#eee8d5',
  surfaceElevated: '#fdf6e3',
  border: '#d3cbb7',
  borderSubtle: '#e4dcc8',
  ink: '#073642',
  inkSecondary: '#586e75',
  inkMuted: '#839496',
  link: '#268bd2',
  selected: '#e4dcc8',
  surfaceInset: '#fdf6e3',
  gradient: SOLARIZED_GRADIENT,
  series: SOLARIZED_SERIES,
  radius: 4,
} satisfies ThemeTokens;

export const SOLARIZED_DARK_TOKENS = {
  primary: '#268bd2',
  surface: '#002b36',
  surfaceCard: '#073642',
  surfaceElevated: '#0a404e',
  border: '#24525d',
  borderSubtle: '#0a404e',
  ink: '#eee8d5',
  inkSecondary: '#93a1a1',
  inkMuted: '#839496',
  link: '#2aa198',
  selected: '#0a404e',
  surfaceInset: '#00212a',
  gradient: SOLARIZED_GRADIENT,
  series: SOLARIZED_SERIES,
  radius: 4,
} satisfies ThemeTokens;

export const CONTRAST_LIGHT_TOKENS = {
  primary: '#0033cc',
  surface: '#ffffff',
  surfaceCard: '#ffffff',
  surfaceElevated: '#ffffff',
  border: '#000000',
  borderSubtle: '#4b4b4b',
  ink: '#000000',
  inkSecondary: '#1a1a1a',
  inkMuted: '#333333',
  link: '#0033cc',
  selected: '#ffe94d',
  surfaceInset: '#ffffff',
  gradient: ['#000000', '#0033cc', '#000000'],
  series: CONTRAST_LIGHT_SERIES,
  radius: 2,
} satisfies ThemeTokens;

export const CONTRAST_DARK_TOKENS = {
  primary: '#ffe94d',
  surface: '#000000',
  surfaceCard: '#000000',
  surfaceElevated: '#111111',
  border: '#ffffff',
  borderSubtle: '#bdbdbd',
  ink: '#ffffff',
  inkSecondary: '#f0f0f0',
  inkMuted: '#d0d0d0',
  link: '#7fd4ff',
  selected: '#333300',
  surfaceInset: '#000000',
  gradient: ['#ffffff', '#ffe94d', '#ffffff'],
  series: CONTRAST_DARK_SERIES,
  radius: 2,
} satisfies ThemeTokens;
