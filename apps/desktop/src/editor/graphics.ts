import type { Card, Op, Point, Rect, Shape } from './model';
import type { TexData, TexOperations } from './tex';

export type Artwork = {
  routeToken?: number;
  markup: string;
  width: number;
  height: number;
  bounds: Rect | null;
};
export type SelectionPatch = {
  expired?: boolean;
  edges: [string, string][];
  handles: string;
  bounds: Rect | null;
};
export type DragPatch = SelectionPatch & {
  moved: [string, number, number][];
  resized: [string, string][];
};
interface Snap {
  guides: unknown[];
  gridAxes?: string[];
}
export type VertexOverlay = {
  markup: string;
  count: number;
  remove: boolean;
  canSplit: boolean;
  curve: boolean;
};
interface Results {
  'art.vertices': VertexOverlay;
  constrained: boolean;
  appearance: {
    radius: number | null;
    maxRadius: number;
    opacity: boolean;
    shadow: boolean;
    gradient: boolean;
  };
  'gesture.sketch': (Snap & Rect & { ops: Op[]; locked: boolean; point: Point }) | null;
  'gesture.dimension': { w?: number; h?: number };
  ink: string;
  blue: string;
  'ShapeLibrary.groups': [string, string, number][];
  'ShapeLibrary.cards': Card[];
  'ShapeLibrary.get': Card | null;
  'ShapeLibrary.commonLabels': string[];
  'ShapeLibrary.ranks': number[];
  'ShapeLibrary.sync': void;
  'art.labels': void;
  'art.thumb': string;
  'art.sketch': string;
  'art.candidate': string;
  'art.compare': { left: string; right: string; focus: string; full: string };
  'art.strip': { colors: string[]; normal: number; node: Shape } | null;
  'art.draw': Artwork;
  'art.selection': SelectionPatch;
  'tex.prepare': TexData;
  'tex.operations': TexOperations;
  'overlay.grid': string;
  'overlay.guides': string;
  'overlay.placement': string;
  'overlay.box': string;
  'gesture.tile': (Snap & { x: number; y: number; atMm: Point }) | null;
  'gesture.patch':
    | (Snap & {
        vertices?: VertexOverlay;
        angle?: number;
        size?: Point;
        locked?: boolean;
        ops: Op[];
        point?: Point;
        artwork?: DragPatch;
      })
    | null;
  'gesture.finish': void;
  'gesture.marquee': { ids: string[] };
  'gesture.insert': Point;
  'gesture.nudge': Op[];
  'gesture.delta': Point;
  'gesture.duplicate': Op[];
  'gesture.align': Op[];
  'gesture.bend': Op[];
  'view.position': Record<'width' | 'height' | 'left' | 'top', number>;
  'view.percent': number;
  'view.fit': number;
  'view.zoom': [number, Point];
  'view.region': [number, number, number, number];
  'view.pointer': Point;
  'view.drag': { ux: number; uy: number; dx: number; dy: number; started: boolean };
  'view.pan': Point;
  'view.wheel': number;
  'view.pinch': number;
  'view.grid': string;
  'view.ticks': string;
  'view.highlight': [number, number, number, number];
  'view.origin': Point;
  'view.track': Point;
  'view.guidePercent': number;
}

// Keep full bitmaps outside the WASM heap. Drop object URLs when the last
// visible canvas or proposal using a given photo disappears.
export interface PhotoDelta {
  reset: boolean;
  drop: string[];
  add: Record<string, string>;
}
const photoUrls = new Map<string, string>();
export function photoUrl(base64: string) {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
  return URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
}
export function updatePhotos(delta: PhotoDelta) {
  for (const key of delta.reset ? [...photoUrls.keys()] : delta.drop) {
    const url = photoUrls.get(key);
    if (url) URL.revokeObjectURL(url);
    photoUrls.delete(key);
  }
  for (const [key, source] of Object.entries(delta.add)) {
    if (!photoUrls.has(key)) photoUrls.set(key, photoUrl(source));
  }
}
const attach = (markup: string) =>
  markup.replace(/href="scidraw-photo:([a-f0-9]{64})"/g, (_, key: string) => {
    const url = photoUrls.get(key);
    return url ? `href="${url}"` : '';
  });

// Operation names and return values mirror scidraw_canvas::dispatch.
export function graphics<K extends keyof Results>(action: K, ...args: unknown[]): Results[K] {
  const value = window.scidrawGraphics(action, ...args) as Results[K];
  if (action === 'art.candidate') return attach(value as string) as Results[K];
  if (photoUrls.size) {
    if (action === 'art.draw') {
      const art = value as Artwork;
      art.markup = attach(art.markup);
    } else if (action === 'art.compare') {
      const pair = value as Results['art.compare'];
      pair.left = attach(pair.left);
      pair.right = attach(pair.right);
    } else if (action === 'gesture.patch') {
      const patch = value as Results['gesture.patch'];
      for (const row of patch?.artwork?.resized ?? []) row[1] = attach(row[1]);
    }
  }
  return value;
}
