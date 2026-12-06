import { createRef } from 'react';
import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { frameOutcome, useViewerStream } from '@/flows/screen/useViewerStream';
import { createFakePort } from '@/ipc/fake';
import { screenMessage } from '@/ipc/fake/screen';

describe('useViewerStream', () => {
  it('answers frames arriving after it closed as discarded, so credits come back', async () => {
    const port = createFakePort({ scenario: 'linked', stepMs: 0 });
    const sink: { deliver?: (m: ArrayBuffer) => void } = {};
    vi.spyOn(port, 'screenAttach').mockImplementation((_, onMessage) => {
      sink.deliver = onMessage;
      return Promise.resolve();
    });
    const done = vi.spyOn(port, 'screenFrameDone').mockResolvedValue();
    const hook = renderHook(() => useViewerStream(port, 7, createRef()));
    await waitFor(() => {
      expect(sink.deliver).toBeDefined();
    });
    hook.unmount();
    sink.deliver?.(screenMessage(1, true, 5, new Uint8Array([1])));
    expect(done).toHaveBeenCalledWith(7, 5, { kind: 'discarded', awaiting_key: false });
  });

  it('maps decoder outcomes to what the engine takes back', () => {
    expect(frameOutcome({ kind: 'decoded', decodeMs: 3.6 })).toEqual({
      kind: 'decoded',
      decode_ms: 4,
    });
    expect(frameOutcome({ kind: 'discarded', awaitingKey: true })).toEqual({
      kind: 'discarded',
      awaiting_key: true,
    });
    expect(frameOutcome({ kind: 'failed' })).toEqual({ kind: 'failed' });
  });
});
