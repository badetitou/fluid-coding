import { iconPaths, type IconName } from './icons';
export type { IconName } from './icons';

interface IconProps { name: IconName; size?: number; className?: string; }

/** Inline stroke icon, same approach as layout/NavMark. Decorative: the parent button carries the aria-label. */
export function Icon({ name, size = 16, className }: IconProps) {
  const dots = name === 'grip' || name === 'more';
  const classes = ['icon', dots ? 'icon-dots' : '', className ?? ''].filter(Boolean).join(' ');
  return (
    <svg className={classes} data-icon={name} width={size} height={size} viewBox="0 0 24 24"
      aria-hidden="true" focusable="false"><path d={iconPaths[name]} /></svg>
  );
}
