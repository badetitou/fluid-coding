import {
  themeIdSchema,
  type ThemeDefinition,
  type ThemeId,
  type ThemeMode,
} from '@fluid-coding/contracts';
import {
  BADETITOU_DARK_TOKENS,
  BADETITOU_LIGHT_TOKENS,
  CONTRAST_DARK_TOKENS,
  CONTRAST_LIGHT_TOKENS,
  FLUID_DARK_TOKENS,
  SOLARIZED_DARK_TOKENS,
  SOLARIZED_LIGHT_TOKENS,
} from './tokens';

/** The six machine-level themes; ids are the shared contract's stable ids. */
const themes: Record<ThemeId, ThemeDefinition> = {
  'fluid-dark': {
    id: 'fluid-dark',
    label: 'fluid dark',
    description: 'The original fluid-coding workbench palette.',
    dark: FLUID_DARK_TOKENS,
  },
  'badetitou-light': {
    id: 'badetitou-light',
    label: 'badetitou light',
    description: 'fluid default: grays, borders over shadows, green-blue-purple accents.',
    light: BADETITOU_LIGHT_TOKENS,
  },
  'badetitou-dark': {
    id: 'badetitou-dark',
    label: 'badetitou dark',
    description: 'fluid default: grays, borders over shadows, green-blue-purple accents.',
    dark: BADETITOU_DARK_TOKENS,
  },
  'solarized-light': {
    id: 'solarized-light',
    label: 'Solarized light',
    description: 'Ethan Schoonover’s low-contrast palette, warm in light mode.',
    light: SOLARIZED_LIGHT_TOKENS,
  },
  'solarized-dark': {
    id: 'solarized-dark',
    label: 'Solarized dark',
    description: 'Ethan Schoonover’s low-contrast palette, cool in dark mode.',
    dark: SOLARIZED_DARK_TOKENS,
  },
  'high-contrast': {
    id: 'high-contrast',
    label: 'High contrast',
    description: 'Black and white with strong borders, for readability.',
    light: CONTRAST_LIGHT_TOKENS,
    dark: CONTRAST_DARK_TOKENS,
  },
};

/** Default mode of each theme. High contrast follows the OS in CSS (dark first). */
const themeModes: Record<ThemeId, ThemeMode> = {
  'fluid-dark': 'dark',
  'badetitou-light': 'light',
  'badetitou-dark': 'dark',
  'solarized-light': 'light',
  'solarized-dark': 'dark',
  'high-contrast': 'dark',
};

const themeIds = themeIdSchema.options;

export const themeOptions = themeIds.map((id) => ({
  id,
  label: themes[id].label,
  mode: themeModes[id],
}));
