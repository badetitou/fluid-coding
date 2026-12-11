import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';

export type NavMarkName =
  | 'now'
  | 'ai'
  | 'structure'
  | 'changes'
  | 'tags'
  | 'tasks'
  | 'teams'
  | 'plugins'
  | 'settings'
  | 'more';

/**
 * Distinct stroke glyphs for the narrow rail: each destination gets a shape that
 * says what it is, instead of abstract squares and circles.
 */
const shapes: Record<NavMarkName, ReactNode> = {
  now: (
    <>
      <path d="M3.5 10.5 12 4l8.5 6.5" />
      <path d="M5.5 9.3V20h13V9.3" />
      <path d="M9.5 20v-6h5v6" />
    </>
  ),
  structure: (
    <>
      <rect x="9" y="3" width="6" height="4" rx="1" />
      <rect x="3" y="17" width="6" height="4" rx="1" />
      <rect x="15" y="17" width="6" height="4" rx="1" />
      <path d="M12 7v5M6 17v-5h12v5" />
    </>
  ),
  ai: (
    <>
      <path d="M12 3.5l1.9 4.6 4.6 1.9-4.6 1.9L12 16.5l-1.9-4.6-4.6-1.9 4.6-1.9L12 3.5Z" />
      <path d="M19 15.5l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8.8-2Z" />
    </>
  ),
  changes: (
    <>
      <path d="M6 3h8l4 4v14H6z" />
      <path d="M14 3v4h4" />
      <path d="M9 11h5m-2.5-2.5v5M9 17h5" />
    </>
  ),
  tags: (
    <>
      <path d="M12.6 3H20v7.4l-9.3 9.3a2 2 0 0 1-2.8 0l-4.6-4.6a2 2 0 0 1 0-2.8L12.6 3Z" />
      <circle cx="16.5" cy="6.5" r="1.3" />
    </>
  ),
  tasks: (
    <>
      <rect x="3.5" y="4" width="7" height="7" rx="1.5" />
      <path d="m5.5 7.5 1.3 1.3L9.2 6.4" />
      <rect x="3.5" y="14" width="7" height="7" rx="1.5" />
      <path d="M13 7.5h7.5M13 17.5h5" />
    </>
  ),
  plugins: (
    <>
      <rect x="4" y="4" width="7" height="7" rx="1.5" />
      <rect x="13" y="4" width="7" height="7" rx="1.5" />
      <rect x="4" y="13" width="7" height="7" rx="1.5" />
      <path d="M16.5 13v7M13 16.5h7" />
    </>
  ),
  teams: (
    <>
      <circle cx="12" cy="7.5" r="3" />
      <path d="M6.5 20v-1.5a5.5 5.5 0 0 1 11 0V20" />
      <circle cx="4.5" cy="10.5" r="2" />
      <circle cx="19.5" cy="10.5" r="2" />
      <path d="M1.5 18v-.8a3 3 0 0 1 3-3M22.5 18v-.8a3 3 0 0 0-3-3" />
    </>
  ),
  more: (
    <>
      <circle cx="5.5" cy="12" r="1.4" />
      <circle cx="12" cy="12" r="1.4" />
      <circle cx="18.5" cy="12" r="1.4" />
    </>
  ),
  settings: (
    <>
      <path d="M12.2 2.5h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.5a2 2 0 0 1-1 1.7l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7v.2a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.7v-.5a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7v-.2a2 2 0 0 0-2-2Z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
};

/** Stroke glyph scaled from the rail width; brighter on hover and on the current destination. */
export const MARK =
  'size-(--rail-icon) shrink-0 fill-none stroke-current stroke-[1.8] opacity-85 [stroke-linecap:round] [stroke-linejoin:round] group-hover:opacity-100 group-aria-[current=page]:opacity-100 group-data-[active=true]:opacity-100';

export const navMarkNames = Object.keys(shapes) as NavMarkName[];

export function NavMark({ name, className }: { name: NavMarkName; className?: string }) {
  return (
    <svg
      className={cn(MARK, className)}
      data-mark={name}
      viewBox="0 0 24 24"
      aria-hidden="true"
      focusable="false"
    >
      {shapes[name]}
    </svg>
  );
}
