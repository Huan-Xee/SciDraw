import { tr } from '../i18n.ts';
// The same synchronous ABI is used by the browser and the differential tests.
interface CanvasExports {
  memory: WebAssembly.Memory;
  prepare(length: number): number;
  compute(): number;
  output(): number;
}
export function bindCanvas(instance: WebAssembly.Instance) {
  const wasm = instance.exports as WebAssembly.Exports & CanvasExports;
  const encoder = new TextEncoder(),
    decoder = new TextDecoder('utf-8', { fatal: true });
  return (action: string, ...args: unknown[]): unknown => {
    const bytes = encoder.encode(JSON.stringify([action, args]));
    const at = wasm.prepare(bytes.length);
    if (!at) throw new Error(tr('画布请求过大'));
    new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
    const size = wasm.compute();
    // compute can grow the WebAssembly memory and detach the previous view.
    const result = JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.output(), size)));
    if ('Err' in result) throw Object.assign(new Error(result.Err.message || action), result.Err);
    return result.Ok;
  };
}
