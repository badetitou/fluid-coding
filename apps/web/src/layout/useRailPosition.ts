import { useEffect, useState } from 'react';
import type { RailPosition } from '@fluid-coding/contracts';
import { settingsApi } from '../api/settings';
import { railPositionChangedEvent } from '../settings/events';

export function useRailPosition(): RailPosition {
  const [position, setPosition] = useState<RailPosition>('left');

  useEffect(() => {
    let active = true;
    void settingsApi
      .general()
      .then((settings) => {
        if (active) setPosition(settings.railPosition);
      })
      .catch((cause: unknown) => {
        console.warn('Could not load the navigation bar position; using left.', cause);
      });
    const onChange = (event: Event) => {
      setPosition((event as CustomEvent<RailPosition>).detail);
    };
    window.addEventListener(railPositionChangedEvent, onChange);
    return () => {
      active = false;
      window.removeEventListener(railPositionChangedEvent, onChange);
    };
  }, []);

  return position;
}
