import type { RailPosition } from '@fluid-coding/contracts';

export const railPositionChangedEvent = 'fluid:rail-position-changed';

export function announceRailPosition(position: RailPosition): void {
  window.dispatchEvent(
    new CustomEvent<RailPosition>(railPositionChangedEvent, { detail: position }),
  );
}
