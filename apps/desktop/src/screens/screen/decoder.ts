/**
 * Viewer-side decoding of a shared screen: parses the framed messages the Rust side sends
 * and feeds them to WebCodecs, reporting one outcome per frame so the sharer gets its
 * credits back.
 */

/** Header: `u8 kind, u8 key, u64 seq, u64 pts_us`, little-endian. */
const HEADER_LEN = 18;

/** Codecs the viewer may advertise, in preference order, with their WebCodecs strings. */
const CODECS = { h264: 'avc1.42E01F', vp8: 'vp8' } as const;

/** A codec the sharer can encode with. */
export type ScreenCodec = keyof typeof CODECS;

/** One message from the Rust side, parsed. */
export type ScreenMessage =
  | { kind: 'config'; config: VideoDecoderConfig }
  | { kind: 'frame'; key: boolean; seq: bigint; ptsUs: bigint; data: Uint8Array }
  | { kind: 'invalid' };

/**
 * What happened to one frame; every frame `seq` gets exactly one. `awaitingKey` marks a
 * frame dropped because decoding resumes only at a key frame (after a hide, a new config
 * or a failure), so the caller can ask the sharer for one.
 */
export type DecodeOutcome =
  | { kind: 'decoded'; decodeMs: number }
  | { kind: 'failed' }
  | { kind: 'discarded'; awaitingKey: boolean };

/** Injection points for tests; each defaults to the browser's own. */
export interface DecoderDeps {
  VideoDecoder: typeof VideoDecoder;
  EncodedVideoChunk: typeof EncodedVideoChunk;
  isHidden: () => boolean;
  now: () => number;
}

/** Handle returned by {@link createDecoder}. */
export interface ScreenDecoder {
  push(buf: ArrayBuffer): void;
  close(): void;
}

/** Frames allowed in the decoder before the oldest is reported `discarded`. */
const MAX_PENDING = 2;

/** Chunks queued inside the decoder beyond which it counts as stalled and is reset. */
const MAX_DECODE_QUEUE = 4;

const DISCARDED: DecodeOutcome = { kind: 'discarded', awaitingKey: false };

/** Parses one message; anything malformed is `{ kind: 'invalid' }`, never a throw. */
export function parseMessage(buf: ArrayBuffer): ScreenMessage {
  if (buf.byteLength < HEADER_LEN) return { kind: 'invalid' };
  const view = new DataView(buf);
  const kind = view.getUint8(0);
  const key = view.getUint8(1);
  const payload = new Uint8Array(buf, HEADER_LEN);
  if (key > 1) return { kind: 'invalid' };
  if (kind === 1) {
    return {
      kind: 'frame',
      key: key === 1,
      seq: view.getBigUint64(2, true),
      ptsUs: view.getBigUint64(10, true),
      data: payload,
    };
  }
  if (kind !== 0) return { kind: 'invalid' };
  const config = parseConfig(payload);
  return config ? { kind: 'config', config } : { kind: 'invalid' };
}

function parseConfig(payload: Uint8Array): VideoDecoderConfig | null {
  let raw: unknown;
  try {
    raw = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(payload));
  } catch {
    return null;
  }
  if (typeof raw !== 'object' || raw === null) return null;
  const { codec, size, description } = raw as Record<string, unknown>;
  if (codec !== 'h264' && codec !== 'vp8') return null;
  if (typeof size !== 'object' || size === null) return null;
  const { w, h } = size as Record<string, unknown>;
  if (!isDimension(w) || !isDimension(h)) return null;
  if (description !== null && description !== undefined && !isByteArray(description)) return null;
  const config: VideoDecoderConfig = {
    codec: CODECS[codec],
    codedWidth: w,
    codedHeight: h,
    optimizeForLatency: true,
  };
  if (codec === 'h264' && description) config.description = new Uint8Array(description);
  return config;
}

const isDimension = (v: unknown): v is number => Number.isInteger(v) && (v as number) > 0;
const isByteArray = (v: unknown): v is number[] =>
  Array.isArray(v) && v.every((b) => Number.isInteger(b) && b >= 0 && b <= 255);

/**
 * Decodes a screen stream. `onFrame` receives each drawable frame; the caller must call
 * `VideoFrame.close()` once it has drawn it. `report` gets exactly one outcome per frame
 * `seq`; nothing is reported after `close()`.
 */
export function createDecoder(
  onFrame: (f: VideoFrame) => void,
  report: (seq: bigint, outcome: DecodeOutcome) => void,
  deps: Partial<DecoderDeps> = {},
): ScreenDecoder {
  const Decoder = deps.VideoDecoder ?? globalThis.VideoDecoder;
  const Chunk = deps.EncodedVideoChunk ?? globalThis.EncodedVideoChunk;
  const isHidden = deps.isHidden ?? (() => document.hidden);
  const now = deps.now ?? (() => performance.now());

  // In decode order. `reported` entries still decode (later frames reference them) but
  // their output is dropped.
  let inFlight: { seq: bigint; start: number; reported: boolean }[] = [];
  let config: VideoDecoderConfig | null = null;
  let decoder: VideoDecoder | null = null;
  let needKey = true;
  let closed = false;

  const settle = (outcome: DecodeOutcome) => {
    const entry = inFlight.find((e) => !e.reported);
    if (!entry) return;
    entry.reported = true;
    report(entry.seq, outcome);
  };

  const teardown = () => {
    while (inFlight.some((e) => !e.reported)) settle(DISCARDED);
    inFlight = [];
    if (decoder && decoder.state !== 'closed') decoder.close();
    // Rebuilt lazily at the next key frame, so a config that keeps failing can't loop.
    decoder = null;
    needKey = true;
  };

  const fail = () => {
    settle({ kind: 'failed' });
    teardown();
  };

  const open = (c: VideoDecoderConfig): VideoDecoder => {
    const d = new Decoder({
      output: (frame) => {
        const entry = inFlight.shift();
        if (closed || d !== decoder || !entry || entry.reported) {
          frame.close();
          return;
        }
        entry.reported = true;
        report(entry.seq, { kind: 'decoded', decodeMs: now() - entry.start });
        onFrame(frame);
      },
      error: () => {
        if (!closed && d === decoder) fail();
      },
    });
    decoder = d;
    d.configure(c);
    return d;
  };

  const decodeFrame = (f: Extract<ScreenMessage, { kind: 'frame' }>) => {
    // A skipped frame breaks the reference chain, so decoding resumes at a key frame.
    const hidden = isHidden();
    if (hidden) needKey = true;
    if (hidden || !config) {
      report(f.seq, DISCARDED);
      return;
    }
    if (needKey && !f.key) {
      report(f.seq, { kind: 'discarded', awaitingKey: true });
      return;
    }
    // A stalled decoder would otherwise queue every frame the sharer keeps sending.
    if (decoder && decoder.decodeQueueSize > MAX_DECODE_QUEUE) {
      report(f.seq, { kind: 'failed' });
      teardown();
      return;
    }
    if (inFlight.filter((e) => !e.reported).length >= MAX_PENDING) settle(DISCARDED);
    inFlight.push({ seq: f.seq, start: now(), reported: false });
    try {
      (decoder ?? open(config)).decode(
        new Chunk({ type: f.key ? 'key' : 'delta', timestamp: Number(f.ptsUs), data: f.data }),
      );
      needKey = false;
    } catch {
      fail();
    }
  };

  return {
    push(buf) {
      if (closed) return;
      const msg = parseMessage(buf);
      if (msg.kind === 'frame') decodeFrame(msg);
      else if (msg.kind === 'config') {
        config = msg.config;
        needKey = true;
        try {
          if (decoder) decoder.configure(config);
          else open(config);
        } catch {
          fail();
        }
      }
    },
    close() {
      if (closed) return;
      closed = true;
      if (decoder && decoder.state !== 'closed') decoder.close();
      decoder = null;
      inFlight = [];
    },
  };
}

/**
 * Codecs this viewer can decode at 1080p, in preference order; `[]` without WebCodecs.
 */
export async function decodableCodecs(
  deps: { VideoDecoder?: Pick<typeof VideoDecoder, 'isConfigSupported'> | undefined } = {},
): Promise<ScreenCodec[]> {
  const Decoder = 'VideoDecoder' in deps ? deps.VideoDecoder : globalThis.VideoDecoder;
  if (!Decoder) return [];
  const names = Object.keys(CODECS) as ScreenCodec[];
  const supported = await Promise.all(
    names.map((name) =>
      Decoder.isConfigSupported({ codec: CODECS[name], codedWidth: 1920, codedHeight: 1080 })
        .then((s) => s.supported === true)
        .catch(() => false),
    ),
  );
  return names.filter((_, i) => supported[i]);
}
