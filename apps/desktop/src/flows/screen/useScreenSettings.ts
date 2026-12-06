import { useCallback, useEffect, useState } from 'react';
import type { ScreenSettings } from '../../bindings/ScreenSettings';
import type { CarrovaPort } from '../../engine/types';

/**
 * Settings › Screen sharing (`null` until loaded). A change shows at once;
 * if it cannot be saved, `failed` says so and the saved ones load again.
 */
export function useScreenSettings(port: CarrovaPort): {
  readonly screen: ScreenSettings | null;
  readonly setScreen: (patch: Partial<ScreenSettings>) => void;
  /** The last change could not be saved. */
  readonly failed: boolean;
} {
  const [screen, setLoaded] = useState<ScreenSettings | null>(null);
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => {
    port.screenSettings().then(setLoaded, () => undefined);
  }, [port]);
  useEffect(load, [load]);
  const setScreen = useCallback(
    (patch: Partial<ScreenSettings>) => {
      if (screen === null) return;
      const next = { ...screen, ...patch };
      setLoaded(next);
      setFailed(false);
      port.setScreenSettings(next).catch(() => {
        setFailed(true);
        load();
      });
    },
    [screen, port, load],
  );
  return { screen, setScreen, failed };
}
