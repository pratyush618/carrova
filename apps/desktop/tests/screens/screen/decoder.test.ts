import { describe, expect, it, vi } from 'vitest';
import {
  createDecoder,
  decodableCodecs,
  parseMessage,
  type DecodeOutcome,
} from '@/screens/screen/decoder';

const HEADER = 18;

function message(kind: number, key: number, seq: bigint, pts: bigint, payload: Uint8Array) {
  const buf = new ArrayBuffer(HEADER + payload.length);
  const view = new DataView(buf);
  view.setUint8(0, kind);
  view.setUint8(1, key);
  view.setBigUint64(2, seq, true);
  view.setBigUint64(10, pts, true);
  new Uint8Array(buf, HEADER).set(payload);
  return buf;
}

const config = (codec: string, description: number[] | null = null) =>
  message(
    0,
    0,
    0n,
    0n,
    new TextEncoder().encode(JSON.stringify({ codec, size: { w: 640, h: 480 }, description })),
  );
const frame = (seq: number, key = false) =>
  message(1, key ? 1 : 0, BigInt(seq), BigInt(seq * 1000), new Uint8Array([1, 2, 3]));

interface FakeFrame {
  timestamp: number;
  close: () => void;
}

class FakeDecoder {
  static instances: FakeDecoder[] = [];
  static supported = new Set<string>();
  static isConfigSupported(c: VideoDecoderConfig) {
    return Promise.resolve({ supported: FakeDecoder.supported.has(c.codec), config: c });
  }
  state: CodecState = 'unconfigured';
  configs: VideoDecoderConfig[] = [];
  queue: EncodedVideoChunkInit[] = [];
  get decodeQueueSize() {
    return this.queue.length;
  }
  constructor(private readonly init: VideoDecoderInit) {
    FakeDecoder.instances.push(this);
  }
  configure(c: VideoDecoderConfig) {
    this.configs.push(c);
    this.state = 'configured';
  }
  decode(chunk: EncodedVideoChunkInit) {
    this.queue.push(chunk);
  }
  close() {
    this.state = 'closed';
  }
  /** Outputs the oldest queued chunk as a frame. */
  emit(): FakeFrame {
    const chunk = this.queue.shift();
    if (!chunk) throw new Error('nothing queued');
    const f = { timestamp: chunk.timestamp, close: vi.fn() };
    this.init.output(f as unknown as VideoFrame);
    return f;
  }
  fail() {
    this.state = 'closed';
    this.queue = [];
    this.init.error(new DOMException('boom', 'EncodingError'));
  }
}

// The fake chunk is just its init dictionary, so the fake decoder can read it back.
const FakeChunk = function (init: EncodedVideoChunkInit) {
  return init;
} as unknown as typeof EncodedVideoChunk;

function setup(hidden = false) {
  FakeDecoder.instances = [];
  const frames: VideoFrame[] = [];
  const reports: [bigint, DecodeOutcome][] = [];
  const state = { hidden, now: 0 };
  const decoder = createDecoder(
    (f) => frames.push(f),
    (seq, outcome) => reports.push([seq, outcome]),
    {
      VideoDecoder: FakeDecoder as unknown as typeof VideoDecoder,
      EncodedVideoChunk: FakeChunk,
      isHidden: () => state.hidden,
      now: () => state.now,
    },
  );
  const fake = () => {
    const d = FakeDecoder.instances.at(-1);
    if (!d) throw new Error('no decoder');
    return d;
  };
  return { decoder, frames, reports, state, fake };
}

const kinds = (reports: [bigint, DecodeOutcome][]) =>
  reports.map(([seq, o]) => [Number(seq), o.kind] as const);

describe('screen frame decoder', () => {
  it('parses_config_and_frame_headers', () => {
    expect(parseMessage(config('h264', [1, 100, 0, 31]))).toEqual({
      kind: 'config',
      config: {
        codec: 'avc1.42E01F',
        codedWidth: 640,
        codedHeight: 480,
        description: new Uint8Array([1, 100, 0, 31]),
        optimizeForLatency: true,
      },
    });
    expect(parseMessage(config('vp8'))).toEqual({
      kind: 'config',
      config: { codec: 'vp8', codedWidth: 640, codedHeight: 480, optimizeForLatency: true },
    });
    const big = 2n ** 63n + 5n;
    expect(parseMessage(message(1, 1, big, 33_000n, new Uint8Array([9, 8])))).toEqual({
      kind: 'frame',
      key: true,
      seq: big,
      ptsUs: 33_000n,
      data: new Uint8Array([9, 8]),
    });
  });

  it('short_buffer_is_invalid', () => {
    expect(parseMessage(new ArrayBuffer(17))).toEqual({ kind: 'invalid' });
    expect(parseMessage(message(2, 0, 1n, 0n, new Uint8Array([1])))).toEqual({ kind: 'invalid' });
    expect(parseMessage(message(1, 2, 1n, 0n, new Uint8Array([1])))).toEqual({ kind: 'invalid' });
    expect(parseMessage(message(0, 0, 0n, 0n, new TextEncoder().encode('{nope')))).toEqual({
      kind: 'invalid',
    });
    expect(parseMessage(config('av1'))).toEqual({ kind: 'invalid' });
    expect(parseMessage(config('h264', [256]))).toEqual({ kind: 'invalid' });
  });

  it('decoder_keeps_two_pending', () => {
    const { decoder, frames, reports, fake } = setup();
    decoder.push(config('vp8'));
    decoder.push(frame(1, true));
    decoder.push(frame(2));
    expect(reports).toEqual([]);
    decoder.push(frame(3));
    expect(kinds(reports)).toEqual([[1, 'discarded']]);
    // Frame 1 still decodes (later frames reference it) but is not drawn.
    const dropped = fake().emit();
    expect(dropped.close).toHaveBeenCalledOnce();
    expect(frames).toEqual([]);
    fake().emit();
    fake().emit();
    expect(frames).toHaveLength(2);
    expect(kinds(reports)).toEqual([
      [1, 'discarded'],
      [2, 'decoded'],
      [3, 'decoded'],
    ]);
  });

  it('every_seq_reported_once', () => {
    const { decoder, reports, state, fake } = setup();
    decoder.push(frame(1, true)); // before any config
    decoder.push(config('vp8'));
    decoder.push(frame(2)); // waits for key
    state.now = 10;
    decoder.push(frame(3, true));
    decoder.push(frame(4));
    decoder.push(frame(5));
    decoder.push(frame(6));
    state.now = 17;
    fake().emit();
    fake().emit();
    fake().emit();
    decoder.push(frame(7));
    fake().fail();
    decoder.push(frame(8));
    decoder.push(frame(9, true));
    decoder.close();
    decoder.push(frame(10, true));
    fake().emit();
    const seqs = reports.map(([s]) => Number(s)).sort((a, b) => a - b);
    expect(seqs).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(reports.find(([s]) => s === 5n)?.[1]).toEqual({ kind: 'decoded', decodeMs: 7 });
  });

  it('failed_decode_waits_for_key', () => {
    const { decoder, reports, fake } = setup();
    decoder.push(config('vp8'));
    decoder.push(frame(1, true));
    decoder.push(frame(2));
    const broken = fake();
    broken.fail();
    expect(kinds(reports)).toEqual([
      [1, 'failed'],
      [2, 'discarded'],
    ]);
    decoder.push(frame(3));
    expect(kinds(reports).at(-1)).toEqual([3, 'discarded']);
    decoder.push(frame(4, true));
    const fresh = fake();
    expect(fresh).not.toBe(broken);
    expect(fresh.configs.map((c) => c.codec)).toEqual(['vp8']);
    fresh.emit();
    expect(kinds(reports).at(-1)).toEqual([4, 'decoded']);
    expect(reports).toHaveLength(4);
  });

  it('hidden_viewer_discards_and_acks', () => {
    const { decoder, frames, reports, state, fake } = setup(true);
    decoder.push(config('vp8'));
    decoder.push(frame(1, true));
    decoder.push(frame(2));
    expect(kinds(reports)).toEqual([
      [1, 'discarded'],
      [2, 'discarded'],
    ]);
    expect(fake().queue).toEqual([]);
    state.hidden = false;
    // Skipped frames broke the reference chain: wait for a key frame.
    decoder.push(frame(3));
    expect(kinds(reports).at(-1)).toEqual([3, 'discarded']);
    decoder.push(frame(4, true));
    fake().emit();
    expect(frames).toHaveLength(1);
    expect(kinds(reports).at(-1)).toEqual([4, 'decoded']);
  });

  it('reconfigures_on_new_config', () => {
    const { decoder, reports, fake } = setup();
    decoder.push(config('vp8'));
    decoder.push(frame(1, true));
    decoder.push(config('h264'));
    expect(fake().configs.map((c) => c.codec)).toEqual(['vp8', 'avc1.42E01F']);
    expect(FakeDecoder.instances).toHaveLength(1);
    decoder.push(frame(2));
    expect(kinds(reports)).toEqual([[2, 'discarded']]);
    fake().emit(); // frame 1, decoded before the switch, still shows
    decoder.push(frame(3, true));
    fake().emit();
    expect(kinds(reports)).toEqual([
      [2, 'discarded'],
      [1, 'decoded'],
      [3, 'decoded'],
    ]);
  });

  it('stalled_decoder_is_reset_and_memory_bounded', () => {
    const { decoder, reports, fake } = setup();
    decoder.push(config('vp8'));
    decoder.push(frame(1, true));
    for (let seq = 2; seq <= 5; seq++) decoder.push(frame(seq));
    const stalled = fake();
    expect(stalled.decodeQueueSize).toBe(5);
    decoder.push(frame(6));
    expect(stalled.state).toBe('closed');
    expect(stalled.decodeQueueSize).toBe(5);
    expect(kinds(reports)).toEqual([
      [1, 'discarded'],
      [2, 'discarded'],
      [3, 'discarded'],
      [6, 'failed'],
      [4, 'discarded'],
      [5, 'discarded'],
    ]);
    decoder.push(frame(7));
    decoder.push(frame(8, true));
    const fresh = fake();
    expect(fresh).not.toBe(stalled);
    expect(fresh.decodeQueueSize).toBe(1);
    fresh.emit();
    expect(kinds(reports).slice(-2)).toEqual([
      [7, 'discarded'],
      [8, 'decoded'],
    ]);
    expect(reports).toHaveLength(8);
  });

  it('discards_while_waiting_flag_awaiting_key', () => {
    const { decoder, reports, state, fake } = setup();
    const outcome = (seq: number) => reports.find(([s]) => s === BigInt(seq))?.[1];
    decoder.push(frame(1)); // no config yet: nothing a key frame would fix
    decoder.push(config('vp8'));
    decoder.push(frame(2)); // after (re)configure
    decoder.push(frame(3, true));
    decoder.push(frame(4));
    decoder.push(frame(5));
    decoder.push(frame(6)); // pending overflow: not a key wait
    state.hidden = true;
    decoder.push(frame(7)); // hidden: a key frame would not help yet
    state.hidden = false;
    decoder.push(frame(8)); // after hide
    decoder.push(frame(9, true));
    fake().fail(); // the oldest in flight (6) fails, the rest are dropped
    decoder.push(frame(10)); // after failure
    expect(outcome(1)).toEqual({ kind: 'discarded', awaitingKey: false });
    expect(outcome(2)).toEqual({ kind: 'discarded', awaitingKey: true });
    expect(outcome(3)).toEqual({ kind: 'discarded', awaitingKey: false });
    expect(outcome(7)).toEqual({ kind: 'discarded', awaitingKey: false });
    expect(outcome(8)).toEqual({ kind: 'discarded', awaitingKey: true });
    expect(outcome(6)).toEqual({ kind: 'failed' });
    expect(outcome(9)).toEqual({ kind: 'discarded', awaitingKey: false });
    expect(outcome(10)).toEqual({ kind: 'discarded', awaitingKey: true });
  });

  it('decodable_codecs_filters_unsupported', async () => {
    FakeDecoder.supported = new Set(['vp8']);
    const VideoDecoder = FakeDecoder as unknown as typeof globalThis.VideoDecoder;
    await expect(decodableCodecs({ VideoDecoder })).resolves.toEqual(['vp8']);
    FakeDecoder.supported = new Set(['vp8', 'avc1.42E01F']);
    await expect(decodableCodecs({ VideoDecoder })).resolves.toEqual(['h264', 'vp8']);
  });

  it('no_webcodecs_means_no_codecs', async () => {
    await expect(decodableCodecs({ VideoDecoder: undefined })).resolves.toEqual([]);
    await expect(decodableCodecs()).resolves.toEqual([]); // jsdom has no WebCodecs
  });
});
