import { useEffect, useRef, useState } from 'react';
import { Link, useLocation } from 'react-router-dom';
import { NavMark } from './NavMark';
import { isMoreRoute, isPhoneMoreRoute, moreItems, settingsItem, type NavCounts } from './navModel';

/** The clicked link unmounts with the menu, so hand focus to the page instead of losing it. */
function moveFocusToMain() {
  requestAnimationFrame(() => document.getElementById('main')?.focus());
}

/** Disclosure item in the rail: Code, Tags and Teams (plus Settings on phones, where the bar has four slots). */
export function MoreMenu({ counts }: { counts: NavCounts }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLLIElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const { pathname } = useLocation();

  useEffect(() => setOpen(false), [pathname]);

  useEffect(() => {
    if (!open) return;
    const onPointer = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      setOpen(false);
      button.current?.focus();
    };
    document.addEventListener('pointerdown', onPointer);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onPointer);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const items = moreItems(counts);
  const entries = [...items.map((item) => ({ item, phoneOnly: false })), { item: settingsItem, phoneOnly: true }];
  return (
    <li
      className="nav-more"
      ref={root}
      onBlur={(event) => {
        if (open && !root.current?.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
    >
      <button
        ref={button}
        type="button"
        className={`nav-item nav-more-button${isMoreRoute(pathname) ? ' active' : isPhoneMoreRoute(pathname) ? ' phone-active' : ''}`}
        aria-expanded={open}
        aria-controls="nav-more-list"
        title="More"
        onClick={() => setOpen((value) => !value)}
      >
        <NavMark name="more" />
        <span className="nav-label">More</span>
        {counts.proposedTags ? <span className="nav-badge is-violet">{counts.proposedTags}</span> : null}
      </button>
      {open ? (
        <ul id="nav-more-list" className="nav-more-list">
          {entries.map(({ item, phoneOnly }, index) => (
            <li key={item.to} className={phoneOnly ? 'nav-more-phone' : undefined}>
              <Link className="nav-more-link" to={item.to} autoFocus={index === 0} onClick={moveFocusToMain}>
                <NavMark name={item.mark} />
                <span>{item.label}</span>
                {item.badge ? <span className="nav-badge is-violet">{item.badge}</span> : null}
              </Link>
            </li>
          ))}
        </ul>
      ) : null}
    </li>
  );
}
