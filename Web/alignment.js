'use strict';

// This module is loaded only by the interactive canvas. Inputs and outputs are
// in mm, apart from the capture distance in logical screen pixels.
const Alignment = (() => {
  const threshold = 6;
  const mm = (n) => Math.round(n * 1000) / 1000;
  const epsilon = 1e-8;

  function bounds(frames) {
    const x = Math.min(...frames.map((f) => f.x));
    const y = Math.min(...frames.map((f) => f.y));
    return {
      x,
      y,
      w: Math.max(...frames.map((f) => f.x + f.w)) - x,
      h: Math.max(...frames.map((f) => f.y + f.h)) - y,
    };
  }

  // Use the same calculation for rows and columns. a..b is the interval
  // along the active axis, lo..hi is its projection onto the other axis.
  function project(f, axis) {
    return axis === 'x'
      ? { a: f.x, b: f.x + f.w, lo: f.y, hi: f.y + f.h }
      : { a: f.y, b: f.y + f.h, lo: f.x, hi: f.x + f.w };
  }

  function solve(axis, moving, rest, page, radius) {
    const m = project(moving, axis);
    const limit = axis === 'x' ? page.widthMm : page.heightMm;
    const extent = axis === 'x' ? page.heightMm : page.widthMm;
    const length = m.b - m.a;
    const mid = m.a + length / 2;
    let best;
    function offer(delta, priority, guide) {
      const distance = Math.abs(delta);
      if (distance > radius + epsilon || m.a + delta < -epsilon || m.b + delta > limit + epsilon) return;
      if (
        !best ||
        distance < best.distance - epsilon ||
        (Math.abs(distance - best.distance) <= epsilon && priority < best.priority)
      ) {
        best = { delta, distance, priority, guide };
      }
    }

    const refs = rest.map((f) => project(f, axis));
    const line = (at, ref, priority, center = false) => {
      const offset = center ? mid : ref;
      if (Math.abs(at - offset) > radius + epsilon) return;
      offer(at - offset, priority, { axis, kind: 'align', at, center, board: priority >= 4 });
    };
    // At the same distance prefer an established row over the page centre.
    line(0, m.a, 5);
    line(limit, m.b, 5);
    line(limit / 2, mid, 4, true);
    for (const r of refs) {
      line((r.a + r.b) / 2, mid, 1, true);
      line(r.a, m.a, 2);
      line(r.b, m.b, 2);
      line(r.a, m.b, 3);
      line(r.b, m.a, 3);
    }

    // Only adjacent frames in the same row or column can establish a gap.
    // Choose by facing edges, so boxes with different sizes use actual space.
    const row = refs.filter((r) => Math.min(r.hi, m.hi) - Math.max(r.lo, m.lo) > epsilon);
    const left = row.filter((r) => r.b <= m.a + epsilon).sort((u, v) => v.b - u.b);
    const right = row.filter((r) => r.a >= m.b - epsilon).sort((u, v) => u.a - v.a);
    const gap = (a, b, delta, ranges) => {
      if (!a || !b || Math.abs(delta) > radius + epsilon) return;
      if (Math.min(a.hi, b.hi, m.hi) <= Math.max(a.lo, b.lo, m.lo)) return;
      const size = ranges[0][1] - ranges[0][0];
      if (size <= epsilon) return;
      offer(delta, 0, {
        axis,
        kind: 'gap',
        ranges,
        size: mm(size),
        lo: Math.min(a.lo, b.lo, m.lo),
        hi: Math.max(a.hi, b.hi, m.hi),
        extent,
      });
    };
    const [l, ll] = left,
      [r, rr] = right;
    if (l && r) {
      const start = l.b + (r.a - l.b - length) / 2;
      gap(l, r, start - m.a, [
        [l.b, start],
        [start + length, r.a],
      ]);
    }
    if (l && ll) {
      const start = l.b + (l.a - ll.b);
      if (!r || start + length <= r.a + epsilon)
        gap(ll, l, start - m.a, [
          [ll.b, l.a],
          [l.b, start],
        ]);
    }
    if (r && rr) {
      const end = r.a - (rr.a - r.b);
      if (!l || end - length >= l.b - epsilon)
        gap(r, rr, end - m.b, [
          [end, r.a],
          [r.b, rr.a],
        ]);
    }
    if (!best) return { delta: 0 };
    const g = best.guide;
    if (g.kind === 'align') {
      const hits = refs.filter((r) =>
        g.center
          ? Math.abs((r.a + r.b) / 2 - g.at) < epsilon
          : Math.abs(r.a - g.at) < epsilon || Math.abs(r.b - g.at) < epsilon,
      );
      g.lo = g.board ? 0 : Math.min(...hits.map((r) => r.lo));
      g.hi = g.board ? extent : Math.max(...hits.map((r) => r.hi));
    }
    return best;
  }

  const hasGrid = (step) => Number.isFinite(step) && step > 0;

  // The last usable line can be short of the page edge. Keep distant drops
  // outside the board so the document service can still reject them.
  function gridValue(value, step, limit) {
    if (limit < -epsilon || value < -step / 2 || value > limit + step / 2 + epsilon) return;
    const last = Math.floor((limit + epsilon) / step);
    const index = Math.round((value + epsilon) / step);
    return mm(Math.max(0, Math.min(index, last)) * step);
  }

  function point(xy, step, board) {
    if (!hasGrid(step)) return xy;
    const [x, y] = xy;
    return [gridValue(x, step, board.widthMm) ?? x, gridValue(y, step, board.heightMm) ?? y];
  }

  function snap(frame, rest, page, unit, enabled, step) {
    const guides = [];
    const gridAxes = [];
    function position(axis, limit) {
      if (enabled) {
        const { guide, delta } = solve(axis, frame, rest, page, threshold / unit);
        if (guide) {
          guides.push(guide);
          return mm(frame[axis] + delta);
        }
      }
      if (hasGrid(step)) {
        const target = gridValue(frame[axis], step, limit);
        if (target !== undefined) {
          gridAxes.push(axis);
          return target;
        }
      }
      return mm(frame[axis]);
    }
    const x = position('x', page.widthMm - frame.w);
    const y = position('y', page.heightMm - frame.h);
    const moved = { ...frame, x, y };
    for (const g of guides) {
      const m = project(moved, g.axis);
      g.lo = Math.min(g.lo, m.lo);
      g.hi = Math.max(g.hi, m.hi);
    }
    const result = { x, y, guides };
    if (gridAxes.length) result.gridAxes = gridAxes;
    return result;
  }

  function move(doc, ids, dx, dy, unit, enabled = true, step = 0) {
    if (!enabled && !hasGrid(step)) return { dx, dy, guides: [] };
    const moving = [],
      rest = [],
      selected = new Set(ids);
    for (const n of doc.nodes) {
      if (selected.has(n.id) && !n.locks?.position) moving.push(n.frameMm);
      else if (enabled) rest.push(n.frameMm);
    }
    if (!moving.length) return { dx: 0, dy: 0, guides: [] };
    const group = bounds(moving);
    const frame = { ...group, x: group.x + dx, y: group.y + dy };
    const { x, y, ...feedback } = snap(frame, rest, doc.boards[0], unit, enabled, step);
    return { dx: mm(x - group.x), dy: mm(y - group.y), ...feedback };
  }

  function insert(doc, frame, unit, enabled = true, step = 0) {
    if (!enabled && !hasGrid(step)) return { x: frame.x, y: frame.y, guides: [] };
    const rest = enabled ? doc.nodes.map((n) => n.frameMm) : [];
    return snap(frame, rest, doc.boards[0], unit, enabled, step);
  }
  return { move, insert, bounds, point };
})();
