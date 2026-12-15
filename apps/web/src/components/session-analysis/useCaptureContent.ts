import { useEffect, useState } from 'react';
import { settingsApi } from '../../api/settings';

/** Reads `captureContent`: true when any level is on once. `null` while loading or when the setting cannot be read. */
export function useCaptureContent(): boolean | null {
  const [enabled, setEnabled] = useState<boolean | null>(null);

  useEffect(() => {
    let active = true;
    settingsApi
      .general()
      .then((view) => {
        if (active) setEnabled(view.captureContent.length > 0);
      })
      .catch(() => {
        if (active) setEnabled(null);
      });
    return () => {
      active = false;
    };
  }, []);

  return enabled;
}
