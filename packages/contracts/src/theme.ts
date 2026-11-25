import { z } from 'zod';

// Ported from fluid's `shared/theme/tokens.ts`: a theme is plain data, so values
// end up in CSS variables. Colors stay CSS colors without `url(` (no remote
// loads) or `;` (no injection). fluid remains the token contract source.

export type ThemeMode = 'light' | 'dark';

const color = z
  .string()
  .max(64)
  .regex(/^[#a-zA-Z0-9(),.%\s/-]+$/, 'Expected a CSS color')
  .refine((value) => !/url\s*\(/i.test(value) && !value.includes(';'), 'Expected a CSS color');

export const themeIdSchema = z.enum([
  'fluid-dark',
  'badetitou-light',
  'badetitou-dark',
  'solarized-light',
  'solarized-dark',
  'high-contrast',
]);
export type ThemeId = z.infer<typeof themeIdSchema>;

export const themeTokensSchema = z.object({
  primary: color,
  surface: color,
  surfaceCard: color,
  surfaceElevated: color,
  border: color,
  borderSubtle: color,
  ink: color,
  inkSecondary: color,
  inkMuted: color,
  link: color,
  selected: color,
  /** The three stops of the brand gradient bar. */
  gradient: z.tuple([color, color, color]).optional(),
  /** Categorical palette of charts (series, slices). */
  series: z.array(color).min(1).max(20).optional(),
  fontFamily: z
    .string()
    .max(200)
    .regex(/^[\w\s,'"-]+$/)
    .optional(),
  radius: z.number().int().min(0).max(24).optional(),
  controlHeight: z.number().int().min(24).max(56).optional(),
  letterSpacing: z.number().min(0).max(2).optional(),
  shape: z
    .object({
      buttonRadius: z.number().int().min(0).max(24),
      controlRadius: z.number().int().min(0).max(24),
      cardRadius: z.number().int().min(0).max(24),
      pillRadius: z.number().int().min(0).max(999),
    })
    .optional(),
  status: z
    .object({ success: color, warning: color, error: color, info: color.optional() })
    .optional(),
  surfaceInset: color.optional(),
  surfaceButton: color.optional(),
  accentHover: color.optional(),
  badgeBorder: color.optional(),
  navigation: z
    .object({
      background: color,
      ink: color,
      selected: color,
      selectedInk: color,
      radius: z.number().int().min(0).max(24).optional(),
    })
    .optional(),
  /** Per widget type, extra variables handed to that widget. */
  widgets: z.record(z.string(), z.record(z.string().regex(/^[a-zA-Z][\w-]*$/), color)).optional(),
});
export type ThemeTokens = z.infer<typeof themeTokensSchema>;

export const themeDefinitionSchema = z
  .object({
    id: z.string().regex(/^[a-z0-9][a-z0-9-]*$/),
    label: z.string().min(1).max(60),
    description: z.string().max(300).optional(),
    light: themeTokensSchema.optional(),
    dark: themeTokensSchema.optional(),
  })
  .refine((theme) => theme.light || theme.dark, 'A theme defines at least one of "light" and "dark"');
export type ThemeDefinition = z.infer<typeof themeDefinitionSchema>;

/** The tokens of `theme` for `mode`, falling back to the mode it has. */
export function tokensFor(
  theme: ThemeDefinition,
  mode: ThemeMode,
): { mode: ThemeMode; tokens: ThemeTokens } {
  const tokens = theme[mode];
  if (tokens) return { mode, tokens };
  const other: ThemeMode = mode === 'light' ? 'dark' : 'light';
  return { mode: other, tokens: theme[other] as ThemeTokens };
}

export const DEFAULT_SERIES = [
  '#3b82f6',
  '#22c55e',
  '#9333ea',
  '#f59e0b',
  '#ef4444',
  '#06b6d4',
  '#ec4899',
  '#84cc16',
];
