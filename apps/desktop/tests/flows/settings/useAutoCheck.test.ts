import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DAY_MS, useAutoCheck } from '@/flows/settings/useAutoCheck';

interface Props {
  on: boolean | undefined;
  run: () => void;
}

const start = (on: boolean | undefined, everyMs?: number) => {
  const run = vi.fn();
  const hook = renderHook(
    (p: Props) => {
      useAutoCheck(p.on, p.run, everyMs);
    },
    { initialProps: { on, run } },
  );
  return { run, ...hook };
};

describe('useAutoCheck', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('waits for the settings, then checks once', () => {
    const { run, rerender } = start(undefined);
    expect(run).not.toHaveBeenCalled();
    rerender({ on: true, run });
    rerender({ on: true, run });
    vi.advanceTimersByTime(2 * DAY_MS);
    expect(run).toHaveBeenCalledOnce();
  });

  it('repeats daily with the latest check, until turned off', () => {
    const { run, rerender } = start(true, DAY_MS);
    const newer = vi.fn();
    rerender({ on: true, run: newer });
    vi.advanceTimersByTime(DAY_MS);
    expect(run).toHaveBeenCalledOnce();
    expect(newer).toHaveBeenCalledOnce();
    rerender({ on: false, run: newer });
    vi.advanceTimersByTime(3 * DAY_MS);
    expect(newer).toHaveBeenCalledOnce();
  });

  it('never checks while off', () => {
    const { run } = start(false, DAY_MS);
    vi.advanceTimersByTime(3 * DAY_MS);
    expect(run).not.toHaveBeenCalled();
  });
});
