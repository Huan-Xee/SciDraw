'use strict';

// Both JavaScriptCore and the editor use the same, immutable drawing data.
// Keep large paths out of document messages. Decode only requested symbols.
const ShapeLibrary = (() => {
  const directory = new Map(),
    artwork = new Map(),
    items = [];
  const ports = [
    { id: 'in', direction: 'in', at: [0, 0.5] },
    { id: 'out', direction: 'out', at: [1, 0.5] },
    { id: 'top', direction: 'both', at: [0.5, 0] },
    { id: 'bottom', direction: 'both', at: [0.5, 1] },
  ];
  function register(rows, icon) {
    for (const [slug, label, group, source, tags, w, h, width, height, parts, primary] of rows) {
      const type = 'core.lib-' + slug;
      if (directory.has(type)) throw new Error('重复图形 ' + type);
      const item = {
        type,
        label,
        group,
        source,
        tags: tags.split(/\s+/).filter(Boolean),
        kind: 'component',
        sizeMm: [w, h],
        defaults: { title: '' },
        ports,
      };
      items.push(item);
      directory.set(type, item);
      const below =
        icon ||
        ['计算机与网络', '科研', '数学', '图表'].includes(group) ||
        ['UML', '线形箭头'].includes(source);
      artwork.set(type, { width, height, parts, primary, icon: below });
    }
  }
  register(CommonShapes, false);
  register(DiagramShapes, true);
  // Very light UI stencils can disappear on white paper. Darken only those
  // whose entire palette is pale. Retain hue and the order of lightness.
  function adjustContrast(art) {
    const colors = new Set();
    for (const [, fill, stroke] of art.parts) {
      if (fill !== 'none') colors.add(fill);
      if (stroke !== 'none') colors.add(stroke);
    }
    const pigments = new Map();
    let darkest = 255;
    for (const color of colors) {
      if (!color.startsWith('#')) return;
      const rgb = color
        .slice(1)
        .match(/../g)
        .map((value) => parseInt(value, 16));
      darkest = Math.min(darkest, ...rgb);
      pigments.set(color, rgb);
    }
    if (darkest < 180 || darkest === 255) return;
    const adjust = (c) =>
      pigments.has(c)
        ? '#' +
          pigments
            .get(c)
            .map((channel) =>
              Math.round(255 - ((255 - channel) * 116) / (255 - darkest))
                .toString(16)
                .padStart(2, '0'),
            )
            .join('')
        : c;
    for (const part of art.parts) {
      part[1] = adjust(part[1]);
      part[2] = adjust(part[2]);
    }
    art.primary = adjust(art.primary);
  }
  function drawing(type) {
    const art = artwork.get(type);
    if (typeof art.parts === 'string') {
      art.parts = JSON.parse(art.parts);
      adjustContrast(art);
    }
    return art;
  }
  function paint(value, style) {
    if (value === 'none') return value;
    if (value === 'accent') return style.accent || '#215B9C';
    if (value === 'fill') return style.fill || '#EDF3FA';
    if (value === 'ink') return style.ink || '#253653';
    return value;
  }
  // The artwork has only generated absolute paths and solid colour tokens.
  // No strings from the user's file enter thumbnail markup.
  function thumb(type) {
    const { width, height, parts } = drawing(type);
    const pad = Math.max(width, height) * 0.04;
    return `<svg aria-hidden="true" viewBox="${-pad} ${-pad} ${width + 2 * pad} ${height + 2 * pad}" stroke-linejoin="round">${parts.map(([d, fill, stroke, sw]) => `<path d="${d}" fill="${paint(fill, {})}" stroke="${paint(stroke, {})}" stroke-width="${sw}"/>`).join('')}</svg>`;
  }
  function parts(n) {
    const { width, height, parts, icon, primary } = drawing(n.type);
    const { w, h, x, y } = n.frameMm,
      style = n.overrides,
      title = n.params.title;
    const size = ((style.size || 8) * 25.4) / 72,
      bottom = icon && title ? Math.min(h * 0.4, size * 1.6) : 0;
    const sx = w / width,
      sy = (h - bottom) / height;
    const resolve = (value) => (style.accent && value === primary ? style.accent : paint(value, style));
    const result = parts.map(([path, fill, stroke, sw]) => {
      let index = 0;
      const d = path.replace(/[-+]?(?:\d*\.)?\d+(?:e[+-]?\d+)?/gi, (v) =>
        String(G.round(index++ % 2 ? y + v * sy : x + v * sx)),
      );
      return {
        kind: 'path',
        d,
        fill: resolve(fill),
        stroke: resolve(stroke),
        sw: stroke === 'none' ? 0 : G.round(Math.max(0.09, Math.min(2, sw * Math.min(sx, sy)))),
        id: n.id,
      };
    });
    if (title)
      result.push({
        kind: 'text',
        text: title,
        x: G.round(x + w / 2),
        y: G.round(y + (icon ? h - bottom / 2 : h / 2) + size * 0.33),
        size,
        weight: style.weight || 500,
        anchor: 'middle',
        fill: style.ink || '#253653',
        id: n.id,
      });
    return result;
  }
  return { items, get: (t) => directory.get(t), thumb, parts };
})();
