import { describe, expect, it } from 'vitest';

import type { BridgeEvent } from '@/bindings/BridgeEvent';
import { createFakePort } from '@/ipc/fake';
import { screenMessage } from '@/ipc/fake/screen';
import { toBridgeError } from '@/ipc/guards';

/** A fake port with `linked`'s devices, instant steps, and its screen events' kinds. */
async function fake() {
  const port = createFakePort({ scenario: 'linked', stepMs: 0 });
  const events: BridgeEvent[] = [];
  await port.subscribe((event) => events.push(event));
  const screen = () =>
    events.flatMap((e) =>
      e.kind === 'engine' && e.event.event === 'screen_session' ? [e.event.kind] : [],
    );
  return { port, screen };
}

const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

async function code(promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
  } catch (reason: unknown) {
    return toBridgeError(reason).code;
  }
  throw new Error('expected a rejection');
}

describe('the fake port, screen sharing', () => {
  it('acts out a view: requested, live, frames held at two, stopped', async () => {
    const { port, screen } = await fake();
    const id = await port.screenView('p8');
    expect(screen()).toEqual(['requested', 'live']);
    expect((await port.screenSessions(Date.now())).viewing).toEqual([
      { id, peer_name: 'Pixel 8', paused: false },
    ]);

    const messages: ArrayBuffer[] = [];
    await port.screenAttach(id, (m) => messages.push(m));
    for (let i = 0; i < 5; i++) await tick();
    // [kind, key]: the config, the key frame, then one more before it holds.
    const heads = messages.map((m) => [new DataView(m).getUint8(0), new DataView(m).getUint8(1)]);
    expect(heads).toEqual([
      [0, 0],
      [1, 1],
      [1, 0],
    ]);

    await port.screenFrameDone(id, 0, { kind: 'decoded', decode_ms: 3 });
    for (let i = 0; i < 3; i++) await tick();
    expect(messages).toHaveLength(4);

    await port.screenStop(id);
    expect(screen()).toEqual(['requested', 'live', 'ended']);
    expect(await code(port.screenStop(id))).toBe('screen_ended');
  });

  it('refuses a second session and a device that says Never', async () => {
    const { port } = await fake();
    await port.screenView('p8');
    expect(await code(port.screenView('p8'))).toBe('screen_busy');
    expect(await code(port.screenView('d2'))).toBe('known_device');
  });

  it('frames the 18-byte header little-endian', () => {
    const view = new DataView(screenMessage(1, true, 258, new Uint8Array([7])));
    expect(view.byteLength).toBe(19);
    expect([view.getUint8(0), view.getUint8(1)]).toEqual([1, 1]);
    expect(view.getBigUint64(2, true)).toBe(258n);
    expect(view.getUint8(18)).toBe(7);
  });
});
