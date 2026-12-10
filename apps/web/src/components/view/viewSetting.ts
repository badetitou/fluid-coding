/** A switch a review view declares for the shell to draw. Keep the shape small and typed: a new
 * kind of control is a new variant, never an escape hatch. */
export interface ViewToggleSetting {
  kind: 'toggle';
  /** Stable id inside the view; it is also the React key. */
  id: string;
  label: string;
  checked: boolean;
  disabled?: boolean;
  /** Why the control is disabled, shown as the control's title. */
  reason?: string;
  onChange(next: boolean): void;
}

export type ViewSetting = ViewToggleSetting;

/** How many declared switches still read as one header row; past this they fold into the menu. */
export const MAX_INLINE_SETTINGS = 3;

/** Inline while the settings are few, in the "View options" dropdown once they are too many. */
export function settingsLayout(settings: readonly ViewSetting[]): 'inline' | 'menu' {
  return settings.length <= MAX_INLINE_SETTINGS ? 'inline' : 'menu';
}

/** How many declared settings are on; the options toggle shows it. */
export function activeSettings(settings: readonly ViewSetting[]): number {
  return settings.filter((setting) => setting.checked).length;
}
