import { useEffect, useState, type RefObject } from 'react';
import type { ScreenSessionId } from '../../bindings/ScreenSessionId';
import type { CarrovaPort } from '../../engine/types';
import type { FrameOutcome } from '../../bindings/FrameOutcome';
import { createDecoder, parseMessage, type DecodeOutcome } from '../../screens/screen/decoder';

/** A decoder outcome as the engine takes it back. */
export const frameOutcome = (outcome: DecodeOutcome): FrameOutcome =>
  outcome.kind === 'decoded'
    ? { kind: 'decoded', decode_ms: Math.round(outcome.decodeMs) }
    : outcome.kind === 'discarded'
      ? { kind: 'discarded', awaiting_key: outcome.awaitingKey }
      : { kind: 'failed' };

const DISCARDED: FrameOutcome = { kind: 'discarded', awaiting_key: false };

/**
 * Draws session `id`'s picture on `canvas`: attaches to its frames, decodes
 * them and answers every one, so the sharer gets its credits back. Frames
 * still arriving after unmount are answered `discarded`. Says whether a
 * picture has been drawn yet (until then the viewer shows "Connecting…").
 */
export function useViewerStream(
  port: CarrovaPort,
  id: ScreenSessionId,
  canvas: RefObject<HTMLCanvasElement | null>,
): boolean {
  const [drawn, setDrawn] = useState(false);
  useEffect(() => {
    let open = true;
    const done = (seq: bigint, outcome: FrameOutcome) => {
      port.screenFrameDone(id, Number(seq), outcome).catch(() => undefined);
    };
    const decoder = createDecoder(
      (frame) => {
        const target = canvas.current;
        const context = target?.getContext('2d');
        if (target && context) {
          target.width = frame.displayWidth;
          target.height = frame.displayHeight;
          context.drawImage(frame, 0, 0);
          setDrawn(true);
        }
        frame.close();
      },
      (seq, outcome) => {
        done(seq, frameOutcome(outcome));
      },
    );
    port
      .screenAttach(id, (message) => {
        if (open) {
          decoder.push(message);
          return;
        }
        const late = parseMessage(message);
        if (late.kind === 'frame') done(late.seq, DISCARDED);
      })
      .catch(() => undefined);
    return () => {
      open = false;
      decoder.close();
    };
  }, [port, id, canvas]);
  return drawn;
}
