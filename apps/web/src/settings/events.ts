import type { GeneralSettingsView, RailPosition } from '@fluid-coding/contracts';

export const railPositionChangedEvent = 'fluid:rail-position-changed';
export const generalSettingsChangedEvent = 'fluid:general-settings-changed';

export function announceRailPosition(position: RailPosition): void {
  window.dispatchEvent(
    new CustomEvent<RailPosition>(railPositionChangedEvent, { detail: position }),
  );
}

/** The Fluid Agent listens so a newly selected provider is reflected without a reload. */
export function announceGeneralSettings(view: GeneralSettingsView): void {
  window.dispatchEvent(
    new CustomEvent<GeneralSettingsView>(generalSettingsChangedEvent, { detail: view }),
  );
}
