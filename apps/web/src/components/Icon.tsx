import { cn } from '@/lib/utils';
import { iconComponents, type IconName } from './icons';

interface IconProps { name: IconName; size?: number; className?: string; }

/**
 * A lucide-react icon by fluid name. Decorative: the parent button carries the aria-label. The `icon`
 * class stays as the hook legacy descendant rules (`.btn .icon`, …) still target.
 */
export function Icon({ name, size = 16, className }: IconProps) {
  const Glyph = iconComponents[name];
  const dots = name === 'grip' || name === 'more';
  return (
    <Glyph
      className={cn('icon', dots && 'icon-dots', className)}
      data-icon={name}
      size={size}
      aria-hidden="true"
      focusable="false"
    />
  );
}
