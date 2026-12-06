import { describe, expect, it } from 'vitest';
import { parseMessage } from '@/screens/screen/decoder';

// Bytes the Rust bridge sends, pinned by `header_layout_pinned` in
// `src-tauri/tests/screen_frames/unit.rs`: change both or neither.
const CONFIG_HEX =
  '000000000000000000000000000000000000' +
  '7b22636f646563223a22767038222c2273697a65223a7b2277223a3634302c2268223a' +
  '3438307d2c226465736372697074696f6e223a6e756c6c7d';
const KEY_FRAME_HEX = '01010700000000000000758f030000000000deadbeef';

const bytes = (hex: string) =>
  new Uint8Array((hex.match(/../g) ?? []).map((b) => parseInt(b, 16))).buffer;

describe('messages from the Rust bridge', () => {
  it('parses its config', () => {
    expect(parseMessage(bytes(CONFIG_HEX))).toEqual({
      kind: 'config',
      config: { codec: 'vp8', codedWidth: 640, codedHeight: 480, optimizeForLatency: true },
    });
  });

  it('parses its key frame', () => {
    expect(parseMessage(bytes(KEY_FRAME_HEX))).toEqual({
      kind: 'frame',
      key: true,
      seq: 7n,
      ptsUs: 233_333n,
      data: new Uint8Array([0xde, 0xad, 0xbe, 0xef]),
    });
  });
});
