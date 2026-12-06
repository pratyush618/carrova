import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { useScreen } from '@/flows/screen/useScreen';
import { createFakePort } from '@/ipc/fake';

const linked = () => createFakePort({ scenario: 'linked', stepMs: 0 });

describe('useScreen', () => {
  it('asks, goes live, then shows how it ended once stopped', async () => {
    const port = linked();
    const hook = renderHook(() => useScreen(port));
    act(() => {
      hook.result.current.view('p8');
    });
    expect(hook.result.current.asking).toEqual({ device: 'p8', push: false, error: null });
    await waitFor(() => {
      expect(hook.result.current.sessions.viewing).toHaveLength(1);
    });
    expect(hook.result.current.asking).toBeNull();
    const [view] = hook.result.current.sessions.viewing;
    act(() => {
      if (view) hook.result.current.stop(view.id);
    });
    await waitFor(() => {
      expect(hook.result.current.ended).toEqual({
        peer_name: 'Pixel 8',
        title_key: 'stopped_showing',
        why_key: 'stopped',
        minutes: 0,
      });
    });
    expect(hook.result.current.sessions.viewing).toEqual([]);
  });

  it('withdraws a request cancelled before the answer: nothing goes live', async () => {
    const port = linked();
    const stop = vi.spyOn(port, 'screenStop');
    const hook = renderHook(() => useScreen(port));
    act(() => {
      hook.result.current.share('p8');
    });
    act(() => {
      hook.result.current.cancel();
    });
    expect(hook.result.current.asking).toBeNull();
    await waitFor(() => {
      expect(stop).toHaveBeenCalled();
    });
    expect(hook.result.current.sessions.sharing).toBeNull();
  });

  it('says why a request failed', async () => {
    const port = linked();
    const hook = renderHook(() => useScreen(port));
    // Desk PC's screen is Never: it can't be asked for.
    act(() => {
      hook.result.current.view('d2');
    });
    await waitFor(() => {
      expect(hook.result.current.asking?.error?.code).toBe('known_device');
    });
  });

  it('tells the engine which codecs it decodes (none without WebCodecs)', async () => {
    const port = linked();
    const set = vi.spyOn(port, 'screenSetDecoders');
    renderHook(() => useScreen(port, true));
    await waitFor(() => {
      expect(set).toHaveBeenCalledWith([]);
    });
  });
});
