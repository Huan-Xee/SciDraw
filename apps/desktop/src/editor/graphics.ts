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
interface Results {
  ink: string;
  blue: string;
  'ShapeLibrary.groups': [string, string, number][];
  'ShapeLibrary.cards': Card[];
  'ShapeLibrary.get': Card | null;
  'ShapeLibrary.ranks': number[];
  'ShapeLibrary.sync': void;
  'art.thumb': string;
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
  'gesture.patch': (Snap & { ops: Op[]; point?: Point; artwork?: DragPatch }) | null;
  'gesture.finish': void;
  'gesture.marquee': { ids: string[] };
  'gesture.insert': Point;
  'gesture.nudge': Op[];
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

// Operation names and return values mirror scidraw_canvas::dispatch.
export function graphics<K extends keyof Results>(action: K, ...args: unknown[]): Results[K] {
  return window.scidrawGraphics(action, ...args) as Results[K];
}
