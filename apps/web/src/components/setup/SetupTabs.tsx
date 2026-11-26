import { useRef, type KeyboardEvent } from 'react';
import type { SetupMode } from '../../lib/setupCore';

interface SetupTabsProps {
  value: SetupMode;
  onChange(mode: SetupMode): void;
}

const tabs: SetupMode[] = ['guided', 'chat'];

export function SetupTabs({ value, onChange }: SetupTabsProps) {
  const buttons = useRef<Array<HTMLButtonElement | null>>([]);

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return;
    event.preventDefault();
    const step = event.key === 'ArrowRight' ? 1 : -1;
    const next = (index + step + tabs.length) % tabs.length;
    onChange(tabs[next] ?? value);
    buttons.current[next]?.focus();
  };

  return (
    <div className="segmented" role="tablist" aria-label="Refine this project">
      {tabs.map((tab, index) => (
        <button
          key={tab}
          ref={(node) => {
            buttons.current[index] = node;
          }}
          type="button"
          role="tab"
          id={`setup-tab-${tab}`}
          aria-controls={`setup-panel-${tab}`}
          aria-selected={value === tab}
          tabIndex={value === tab ? 0 : -1}
          className="filter-btn"
          data-active={value === tab}
          onClick={() => onChange(tab)}
          onKeyDown={(event) => onKeyDown(event, index)}
        >
          {tab === 'guided' ? 'Guided form' : 'Chat'}
        </button>
      ))}
    </div>
  );
}
