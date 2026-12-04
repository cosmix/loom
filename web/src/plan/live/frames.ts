const HEADER_BYTES = 3;

export const FrameKind = { Sync: 0, DocAwareness: 1, Pointer: 2, View: 3 } as const;
export type FrameKind = (typeof FrameKind)[keyof typeof FrameKind];

export function encodeFrame(kind: FrameKind, channel: number, payload: Uint8Array): Uint8Array {
  const frame = new Uint8Array(HEADER_BYTES + payload.length);
  frame[0] = kind;
  new DataView(frame.buffer).setUint16(1, channel, true);
  frame.set(payload, HEADER_BYTES);
  return frame;
}

export function decodeFrame(buf: ArrayBuffer | Uint8Array) {
  const frame = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  if (frame.length < HEADER_BYTES) return null;
  const kind = frame[0];
  if (
    kind !== FrameKind.Sync &&
    kind !== FrameKind.DocAwareness &&
    kind !== FrameKind.Pointer &&
    kind !== FrameKind.View
  ) {
    return null;
  }
  const view = new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
  return { kind, channel: view.getUint16(1, true), payload: frame.subarray(HEADER_BYTES) };
}
