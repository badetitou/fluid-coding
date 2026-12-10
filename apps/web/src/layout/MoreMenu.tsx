import { useEffect, useState } from 'react';
import { Link, useLocation } from 'react-router-dom';
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { NavMark } from './NavMark';
import { navCell, navItem, navLabel } from './navStyles';
import { isMoreRoute, moreItems, settingsItem } from './navModel';
import { useNarrowRail } from './useNarrowRail';

interface MoreMenuProps {
  /** Which side the rail sits on, so the menu opens towards the content. */
  railPosition?: 'left' | 'right';
}

/** Menu item in the rail: Plugins (plus Settings on phones, where the bar has four slots). */
export function MoreMenu({ railPosition = 'left' }: MoreMenuProps) {
  const [open, setOpen] = useState(false);
  const { pathname } = useLocation();
  const narrow = useNarrowRail();

  useEffect(() => setOpen(false), [pathname]);

  const items = narrow ? [...moreItems(), settingsItem] : moreItems();
  return (
    <li className={navCell}>
      <DropdownMenu open={open} onOpenChange={setOpen}>
        <DropdownMenuTrigger
          data-active={isMoreRoute(pathname)}
          className={navItem(isMoreRoute(pathname))}
          title="More"
        >
          <NavMark name="more" />
          <span className={navLabel}>More</span>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          aria-label="More"
          side={narrow ? 'top' : railPosition === 'right' ? 'left' : 'right'}
          align={narrow ? 'end' : 'start'}
          className="min-w-40 max-sm:min-w-50"
        >
          {items.map((item) => (
            <DropdownMenuItem key={item.to} asChild className="min-h-9 gap-2.5">
              <Link to={item.to}>
                <NavMark name={item.mark} className="size-[18px]" />
                <span>{item.label}</span>
                {item.badge ? (
                  <span className="ml-auto rounded-full bg-info/15 px-1.5 text-xs leading-4 font-bold text-info">
                    {item.badge}
                  </span>
                ) : null}
              </Link>
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    </li>
  );
}
