import { z } from 'zod';

// Mirror of `fluid_core::BrowserPage` and `BrowserError::code()` (ADR-0051). The server owns the
// rules; this only validates responses from `/api/browser/*`.

export const browserPageSchema = z.object({
  url: z.string().min(1),
  title: z.string().min(1).nullable(),
  text: z.string(),
  textTruncated: z.boolean(),
});

export type BrowserPage = z.infer<typeof browserPageSchema>;

/** `GET /api/browser/page` answers `null` until a page has been opened. */
export const browserPageStateSchema = browserPageSchema.nullable();

export const browserErrorCodeSchema = z.enum([
  'invalid_url',
  'unsupported_scheme',
  'blocked_host',
  'no_page',
  'load_failed',
  'timeout',
  'http_status',
  'unsupported_content',
  'too_large',
  'redirect_refused',
]);

export type BrowserErrorCode = z.infer<typeof browserErrorCodeSchema>;

export const browserErrorBodySchema = z.object({
  error: z.string().min(1),
  code: browserErrorCodeSchema,
});
