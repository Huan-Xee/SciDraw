import type { Diagram, Port } from './model';
import type { Artwork, SelectionPatch } from './graphics';

interface Layer {
  page: string;
  routeToken?: number;
  documentId: string;
  revision: number;
  unit: number;
  selected: string[];
  connect: boolean;
  from: Port | null;
  root: Element;
  grips: Element;
  edges: Map<string, Element>;
}

// The mounted SVG owns a Rust route generation, never a second document.
export function createScene(
  canvas: SVGSVGElement,
  draw: (
    doc: Diagram,
    ids: string[],
    unit: number,
    connect: boolean,
    from: Port | null,
    mounted: boolean,
  ) => Artwork,
  focus: (...args: unknown[]) => SelectionPatch,
  highlight: (bounds: Artwork['bounds'], unit: number) => void,
) {
  let layer: Layer | undefined;
  function invalidate() {
    layer = undefined;
  }

  function render(
    doc: Diagram,
    page: string,
    selected: string[],
    unit: number,
    connect: boolean,
    from: Port | null,
  ) {
    const old = layer;
    const { documentId, revision } = doc;
    if (
      !old ||
      old.page !== page ||
      old.documentId !== documentId ||
      old.revision !== revision ||
      canvas.firstElementChild !== old.root ||
      old.grips.parentElement !== old.root
    ) {
      invalidate();
      const art = draw(doc, selected, unit, connect, from, true);
      canvas.innerHTML = art.markup;
      const root = canvas.firstElementChild!;
      const edges = new Map<string, Element>();
      for (const el of root.children) {
        const id = el.getAttribute('data-connector');
        if (id) edges.set(id, el);
      }
      layer = {
        page,
        routeToken: art.routeToken,
        documentId,
        revision,
        unit,
        selected,
        connect,
        from,
        root,
        grips: root.querySelector('[data-grips]')!,
        edges,
      };
      highlight(art.bounds, unit);
      return;
    }

    if (
      old.unit === unit &&
      old.connect === connect &&
      old.from === from &&
      old.selected.length === selected.length &&
      selected.every((id, i) => old.selected[i] === id)
    )
      return;

    // Only connectors being selected, deselected or rescaled need routing.
    // Regular selection changes don't cross the WASM boundary with a full board.
    const routes =
      old.edges.size &&
      (old.unit !== unit ||
        old.selected.some((id) => old.edges.has(id)) ||
        selected.some((id) => old.edges.has(id)));
    const frames = connect ? { nodes: doc.nodes, order: doc.order } : selectionFrames(doc, selected);
    const context = !routes ? frames : old.routeToken ? { ...frames, routeToken: old.routeToken } : doc;
    const patch = focus(context, selected, unit, connect, from, old.selected, old.unit);
    if (patch.expired) {
      invalidate();
      render(doc, page, selected, unit, connect, from);
      return;
    }
    for (const [id, html] of patch.edges) old.edges.get(id)!.innerHTML = html;
    old.grips.innerHTML = patch.handles;
    highlight(patch.bounds, unit);
    Object.assign(old, { unit, selected, connect, from });
  }
  return { render, invalidate };
}

// Only the metadata consumed by Rust's node_handles and alignment::bounds.
export function selectionFrames(doc: Diagram, ids: string[]) {
  if (!ids.length) return { nodes: [] };
  const wanted = new Set(ids);
  const lookup = new Map(doc.nodes.filter((n) => wanted.has(n.id)).map((n) => [n.id, n]));
  const nodes = [];
  for (const id of doc.order) {
    const n = lookup.get(id);
    if (n)
      nodes.push({
        id,
        frameMm: n.frameMm,
        locks: n.locks,
        snapshot: n.snapshot && true,
        ...(n.rotationDeg && { rotationDeg: n.rotationDeg }),
        ...(n.skewDeg && { skewDeg: n.skewDeg }),
        ...(n.flipX && { flipX: true }),
        ...(n.flipY && { flipY: true }),
      });
  }
  return { nodes };
}
