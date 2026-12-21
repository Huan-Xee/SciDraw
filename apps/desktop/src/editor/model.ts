// Data sent by the native document engine. Coordinates are in millimetres.
import type { Snapshot } from '../editor';

export type Point = [number, number];
export type Port = [string, string];
export type Op = Record<string, unknown>;
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface Board {
  id: string;
  widthMm: number;
  heightMm: number;
}

export interface Shape {
  id: string;
  type: string;
  name: string;
  locks: { position?: boolean; params?: boolean; style?: boolean };
  frameMm: Rect;
  rotationDeg: number;
  flipX?: boolean;
  flipY?: boolean;
  skewDeg?: number;
  lockAspect?: boolean;
  params: Record<string, unknown> & { text?: string; title?: string; count?: number; highlight?: number };
  overrides: {
    size?: number;
    accent?: string;
    ink?: string;
    fill?: string;
    opacity?: number;
    radiusMm?: number;
    strokePt?: number;
    gradient?: { end: string; angle: number };
    shadow?: { x: number; y: number; color: string; opacity: number };
  };
  snapshot?: { digest: string };
  from?: never;
  locked?: never;
}

export interface Edge {
  id: string;
  from: Port;
  to: Port;
  points: Point[];
  color?: string;
  locked?: boolean;
  type?: never;
  name?: never;
  locks?: never;
  snapshot?: never;
}

export type Item = Shape | Edge;
export interface Diagram {
  documentId: string;
  title: string;
  revision: number;
  boards: [Board, ...Board[]];
  nodes: Shape[];
  edges: Edge[];
  order: string[];
  guides?: { axis: 'x' | 'y'; mm: number }[];
  groups?: { id: string; members: string[] }[];
}

export interface Card {
  type: string;
  kind: string;
  label: string;
  tags: string[];
  group?: string;
  digest?: string;
  source?: string;
  sizeMm: Point;
  definition?: { category?: string; format?: string };
}

export interface SelectionDelta {
  activePage: string;
  documentId: string;
  revision: number;
  selected: string[];
  selectionVersion: number;
  access: EditorSnapshot['access'];
  pending: string[];
  enabled: boolean;
  statuses: Pick<EditorSnapshot['proposals'][number], 'client' | 'requestId' | 'revision' | 'valid'>[];
}

export interface EditorSnapshot extends Snapshot {
  canRepeat?: boolean;
  selectionVersion: number;
  doc: Diagram;
  catalog: Card[];
  stencilDelta?: unknown;
  photoDelta?: import('./graphics').PhotoDelta;
  events: { diff: Record<string, string[]>; label: string; revision: number; author: string }[];
  installed: { name: string; key: string; license: string }[];
  proposals: {
    client: string;
    requestId: string;
    revision: number;
    valid: boolean;
    ops: Op[];
    preview?: Diagram;
    diff: Record<'created' | 'updated' | 'deleted' | 'rerouted', string[]>;
    summary: Record<string, { count: number; normal: number; highlight: number }>;
  }[];
  cli: string;
  ocrLanguages?: string[];
}

interface Motion {
  px: Point;
  start: Point;
  revision: number;
  moved?: boolean;
}
export interface EditGesture extends Motion {
  mode: 'move' | 'resize' | 'edge' | 'rotate' | 'skew' | 'vertex';
  shift?: boolean;
  key: string;
  ids: string[];
  index?: number;
  control?: number;
  corner?: string;
  point?: string;
  raw?: { dx: number; dy: number; end: Point };
  option?: boolean;
  ops?: Op[];
}
export interface Sketch extends Motion {
  mode: 'sketch';
  type: string;
  end: Point;
  option: boolean;
  shift: boolean;
  ops?: Op[];
}
export type Drag =
  | Sketch
  | EditGesture
  | { mode: 'panel'; client: number; side: string; width: number; moved?: never }
  | (Motion & { mode: 'pan'; pan: Point })
  | (Motion & { mode: 'box'; add: boolean; box?: string[] });
