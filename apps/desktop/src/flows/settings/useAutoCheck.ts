import { useEffect, useRef } from 'react';

export const DAY_MS = 24 * 60 * 60 * 1000;

/**
 * Runs `check` once the settings are known to allow it (`on` is `undefined` until they
 * load), then every `everyMs` while they still do. Only checks: installing stays the user's call.
 */
export function useAutoCheck(on: boolean | undefined, check: () => void, everyMs?: number): void {
  const latest = useRef(check);
  useEffect(() => {
    latest.current = check;
  });
  const checked = useRef(false);
  useEffect(() => {
    if (on !== true) return;
    if (!checked.current) {
      checked.current = true;
      latest.current();
    }
    if (everyMs === undefined) return;
    const timer = setInterval(() => {
      latest.current();
    }, everyMs);
    return () => {
      clearInterval(timer);
    };
  }, [on, everyMs]);
}
