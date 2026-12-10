import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { copyText } from './copyKey';
import { MENU_ITEMS, clampToViewport, menuTarget, type MenuItem } from './model';
import { inspect, type Request } from './store';

const MENU_SIZE = { width: 200, height: 4 + MENU_ITEMS.length * 32 };

/** The entity menu: Inspect, Tag (disabled until tagging exists), Copy entity key. Arrow keys, Home, End, Escape. */
export function EntityMenu({ request, onClose }: { request: Request; onClose: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [copy, setCopy] = useState<'idle' | 'failed'>('idle');
  const at = clampToViewport(request.anchor, MENU_SIZE, { width: window.innerWidth, height: window.innerHeight });

  const buttons = () => Array.from(box.current?.querySelectorAll<HTMLButtonElement>('button') ?? []);
  const back = () => {
    onClose();
    if (request.opener?.isConnected) request.opener.focus({ preventScroll: true });
  };
  const run = (item: MenuItem) => {
    if (item.disabled) return;
    if (item.id === 'inspect') inspect(request.key, request.anchor);
    else void copyText(request.key).then((ok) => (ok ? back() : setCopy('failed')));
  };

  useEffect(() => {
    buttons()[0]?.focus();
    const away = (event: PointerEvent) => {
      if (!box.current?.contains(event.target as Node)) onClose();
    };
    document.addEventListener('pointerdown', away);
    window.addEventListener('blur', onClose);
    return () => {
      document.removeEventListener('pointerdown', away);
      window.removeEventListener('blur', onClose);
    };
    // The menu is mounted per request: the effect runs once.
  }, []);

  const onKeyDown = (event: KeyboardEvent) => {
    const list = buttons();
    if (event.key === 'Escape') back();
    else if (event.key === 'Tab') back();
    else if (event.key.toLowerCase() === 'i') run(MENU_ITEMS[0] as MenuItem);
    else {
      const next = menuTarget(MENU_ITEMS, list.indexOf(document.activeElement as HTMLButtonElement), event.key);
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key) || next < 0) return;
      list[next]?.focus();
    }
    event.preventDefault();
  };

  return (
    <div ref={box} className="fixed z-75 min-w-[200px] rounded-md border bg-popover p-1 text-popover-foreground shadow-md motion-safe:animate-in motion-safe:fade-in-0 motion-safe:duration-100" role="menu" aria-label="Entity actions" style={{ left: at.x, top: at.y }} onKeyDown={onKeyDown} onContextMenu={(event) => event.preventDefault()}>
      {MENU_ITEMS.map((item) => (
        <button
          key={item.id}
          type="button"
          role="menuitem"
          className="flex w-full items-center justify-between gap-2 rounded-sm px-2.5 py-1.5 text-left text-sm outline-none hover:not-aria-disabled:bg-accent focus-visible:bg-accent aria-disabled:cursor-not-allowed aria-disabled:text-muted-foreground"
          aria-disabled={item.disabled ? true : undefined}
          title={item.disabled}
          onClick={() => run(item)}
        >
          {item.id === 'copy' && copy === 'failed' ? 'Copy failed: clipboard blocked' : item.label}
          {item.hint ? <kbd className="font-mono text-xs text-muted-foreground">{item.hint}</kbd> : null}
        </button>
      ))}
    </div>
  );
}
