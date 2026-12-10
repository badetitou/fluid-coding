import { useEffect, useState } from 'react';
import { Link } from 'react-router-dom';
import { analysisHref } from '../../lib/analysisUrl';

export interface HistoryMenuState {
  id: string;
  x: number;
  y: number;
}

interface HistoryMenuProps {
  menu: HistoryMenuState;
  onRename(id: string): void;
  onDelete(id: string): void;
  onClose(): void;
}

/** Floating action menu for one conversation row; closes on Escape or any outside click. */
export function HistoryMenu({ menu, onRename, onDelete, onClose }: HistoryMenuProps) {
  const [confirming, setConfirming] = useState(false);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
    const onPointer = (event: MouseEvent) => {
      if (!(event.target instanceof Element) || !event.target.closest('.history-menu')) onClose();
    };
    document.addEventListener('keydown', onKey);
    document.addEventListener('mousedown', onPointer);
    return () => {
      document.removeEventListener('keydown', onKey);
      document.removeEventListener('mousedown', onPointer);
    };
  }, [onClose]);
  return (
    <div className="history-menu" role="menu" style={{ left: menu.x, top: menu.y }}>
      <Link role="menuitem" to={analysisHref([menu.id])} onClick={onClose}>Analyze</Link>
      <button type="button" role="menuitem" onClick={() => { onRename(menu.id); onClose(); }}>Rename</button>
      {confirming ? (
        <button type="button" role="menuitem" className="is-danger" onClick={() => { onDelete(menu.id); onClose(); }}>
          Confirm delete
        </button>
      ) : (
        <button type="button" role="menuitem" className="is-danger" onClick={() => setConfirming(true)}>Delete</button>
      )}
    </div>
  );
}
