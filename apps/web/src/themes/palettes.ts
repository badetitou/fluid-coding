import type { ThemeId } from '@fluid-coding/contracts';

/**
 * Accent/background values that fluid's tokens do not name. They are derived
 * from each theme's tokens (BRAND colors, DEFAULT_SERIES or SOLARIZED_SERIES),
 * or kept identical to the original fluid-coding shell for `fluid-dark`.
 */
export interface WebPalette {
  teal: string;
  tealDim: string;
  violet: string;
  violetDim: string;
  amber: string;
  amberDim: string;
  red: string;
  redDim: string;
  green: string;
  onAccent: string;
  glow: string;
  railBackground: string;
  topbarBackground: string;
  columnBackground: string;
  editorBackground: string;
  heroStart: string;
}

export const WEB_PALETTES: Record<ThemeId, WebPalette> = {
  'fluid-dark': {
    teal: '#2dd4bf',
    tealDim: '#123a3a',
    violet: '#a78bfa',
    violetDim: '#2a2246',
    amber: '#fbbf24',
    amberDim: '#3a2c12',
    red: '#f87171',
    redDim: '#3a1f26',
    green: '#34d399',
    onAccent: '#041c1b',
    glow: '#14263a',
    railBackground: 'rgba(12, 20, 31, 0.92)',
    topbarBackground: 'rgba(14, 23, 35, 0.9)',
    columnBackground: 'rgba(16, 26, 39, 0.75)',
    editorBackground: '#0b1420',
    heroStart: '#15293a',
  },
  'badetitou-light': {
    teal: '#326fd1',
    tealDim: '#dbeafe',
    violet: '#9333ea',
    violetDim: '#f3e8ff',
    amber: '#9d6507',
    amberDim: '#fef3c7',
    red: '#ce3a3a',
    redDim: '#fee2e2',
    green: '#16823e',
    onAccent: '#ffffff',
    glow: '#e0e7ff',
    railBackground: 'rgba(255, 255, 255, 0.92)',
    topbarBackground: 'rgba(249, 250, 251, 0.92)',
    columnBackground: 'rgba(255, 255, 255, 0.75)',
    editorBackground: '#ffffff',
    heroStart: '#eff6ff',
  },
  'badetitou-dark': {
    teal: '#4387f6',
    tealDim: '#172554',
    violet: '#af68ef',
    violetDim: '#2e1065',
    amber: '#f59e0b',
    amberDim: '#451a03',
    red: '#f05353',
    redDim: '#450a0a',
    green: '#86efac',
    onAccent: '#0b1220',
    glow: '#1e3a8a',
    railBackground: 'rgba(17, 24, 39, 0.92)',
    topbarBackground: 'rgba(17, 24, 39, 0.9)',
    columnBackground: 'rgba(25, 34, 47, 0.75)',
    editorBackground: '#0b1220',
    heroStart: '#172554',
  },
  'solarized-light': {
    teal: '#1d6ba2',
    tealDim: '#e4dcc8',
    violet: '#5c60a7',
    violetDim: '#eee8d5',
    amber: '#816100',
    amberDim: '#eee8d5',
    red: '#c22c29',
    redDim: '#eee8d5',
    green: '#5e6d00',
    onAccent: '#fdf6e3',
    glow: '#fdf6e3',
    railBackground: 'rgba(253, 246, 227, 0.92)',
    topbarBackground: 'rgba(253, 246, 227, 0.92)',
    columnBackground: 'rgba(238, 232, 213, 0.75)',
    editorBackground: '#fdf6e3',
    heroStart: '#eee8d5',
  },
  'solarized-dark': {
    teal: '#3faaa2',
    tealDim: '#0a404e',
    violet: '#9195d3',
    violetDim: '#073642',
    amber: '#bc9519',
    amberDim: '#073642',
    red: '#e87a78',
    redDim: '#073642',
    green: '#91a319',
    onAccent: '#002b36',
    glow: '#002b36',
    railBackground: 'rgba(0, 43, 54, 0.92)',
    topbarBackground: 'rgba(0, 43, 54, 0.9)',
    columnBackground: 'rgba(7, 54, 66, 0.75)',
    editorBackground: '#00212a',
    heroStart: '#073642',
  },
  'high-contrast': {
    teal: '#ffe94d',
    tealDim: '#333300',
    violet: '#7fd4ff',
    violetDim: '#333300',
    amber: '#ffe94d',
    amberDim: '#333300',
    red: '#ff7f7f',
    redDim: '#333300',
    green: '#7fff7f',
    onAccent: '#000000',
    glow: '#000000',
    railBackground: 'rgba(0, 0, 0, 0.92)',
    topbarBackground: 'rgba(0, 0, 0, 0.9)',
    columnBackground: 'rgba(0, 0, 0, 0.75)',
    editorBackground: '#000000',
    heroStart: '#111111',
  },
};
