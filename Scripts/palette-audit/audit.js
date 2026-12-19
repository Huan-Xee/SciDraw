'use strict';

(() => {
  const samples = [],
    rows = [],
    palettes = [];
  const host = window.webkit.messageHandlers;
  const sidebar = Object.create(Sidebar.prototype);
  const graph = new Graph(document.createElement('div'));
  Object.assign(sidebar, {
    graph,
    editorUi: { editor: { graph }, getLibraryExpanded: () => true },
    palettes: {},
    taglist: {},
    recentShapes: [],
    initialDefaultVertexStyle: graph.defaultVertexStyle || {},
    initialDefaultEdgeStyle: graph.defaultEdgeStyle || {},
    addStencilsToIndex: false,
    addSearchPalette() {},
    addCustomEntries() {},
    setDeferredPaletteSize() {},
  });

  // Expand each built-in palette once, including collapsed and optional libraries.
  // Capture at the common item factory so compound templates count as one entry.
  let palette, tag, library;
  sidebar.addEntry = function (tags, factory) {
    const lib = this.currentSearchEntryLibrary;
    return function (...args) {
      tag = tags;
      library = lib;
      try {
        return factory.apply(this, args);
      } finally {
        tag = null;
        library = null;
      }
    };
  };
  sidebar.addPalette = function (id, title, expand, populate) {
    palette = { id, title, offset: rows.length };
    palettes.push(palette);
    const div = document.createElement('div');
    populate(div);
    palette.count = rows.length - palette.offset;
    return div;
  };
  function describe(cell) {
    const g = cell.geometry;
    return {
      style: cell.style,
      value: typeof cell.value === 'string' ? cell.value : cell.value?.textContent,
      vertex: cell.vertex,
      edge: cell.edge,
      children: cell.children?.map(describe),
      geometry: g && { x: g.x, y: g.y, w: g.width, h: g.height },
    };
  }
  sidebar.createItem = function (cells, title, showLabel, showTitle, w, h) {
    samples.push(cells);
    rows.push({
      palette: palette.id,
      paletteTitle: palette.title,
      lib: library?.id,
      tags: tag,
      title,
      w,
      h,
      cells: cells.map(describe),
    });
    return document.createElement('div');
  };
  sidebar.updateEntries();
  sidebar.initPalettes();
  host.entries.postMessage(JSON.stringify({ palettes, rows, errors: [], entries: sidebar.entries }));

  // Retain the original cell objects for painting. Reconstructing cells from the
  // inventory would discard terminals, relative geometry and template metadata.
  document.body.append(graph.container);
  graph.container.style.cssText = 'position:absolute;visibility:hidden;overflow:hidden;width:1px;height:1px';
  graph.foldingEnabled = false;
  graph.gridEnabled = false;
  graph.autoScroll = false;
  graph.setEnabled(false);
  graph.shapeForegroundColor = '#000000';
  graph.shapeBackgroundColor = '#ffffff';
  const doc = mxUtils.parseXml(sheet);
  new mxCodec(doc).decode(doc.documentElement, graph.getStylesheet());
  for (const path of bundles) mxStencilRegistry.loadStencilSet(STENCIL_PATH + '/' + path, null);
  mxStencilRegistry.dynamicLoading = false;
  const oldCanvas = graph.createSvgCanvas;
  graph.createSvgCanvas = function (node) {
    const canvas = oldCanvas.call(this, node);
    canvas.dedupImages = false;
    canvas.pointerEvents = false;
    canvas.allowConvertHtmlToSvg = true;
    const oldText = canvas.text;
    canvas.text = function (...args) {
      // Keep the labels as SVG text. Do not include foreignObject HTML in the output.
      if (args[8] === 'html') {
        const el = document.createElement('div');
        if (typeof args[4] === 'string') el.innerHTML = args[4];
        else if (args[4]?.cloneNode) el.append(args[4].cloneNode(true));
        args[4] = mxUtils.extractTextWithWhitespace(el.childNodes);
        args[8] = '';
      }
      return oldText.apply(this, args);
    };
    return canvas;
  };
  const serializer = new XMLSerializer();
  const base = new URL('.', document.baseURI).href;
  function render(cells, i) {
    try {
      graph.labelsVisible = true;
      graph.pasteCellStyles(
        graph.includeDescendants(cells),
        sidebar.initialDefaultVertexStyle,
        sidebar.initialDefaultEdgeStyle,
      );
      graph.addCells(cells);
      const svg = graph.getSvg(null, 1, 0);
      const w = parseFloat(svg.getAttribute('width')),
        h = parseFloat(svg.getAttribute('height'));
      if (!w || !h || !Number.isFinite(w + h)) throw Error('Invalid dimensions at index ' + i);
      svg.setAttribute('viewBox', '0 0 ' + w + ' ' + h);
      // Remove the random path of the local audit sandbox from linked asset names.
      return serializer.serializeToString(svg).replaceAll(base + 'img/', 'file:///img/');
    } finally {
      graph.getModel().clear();
    }
  }
  host.rendered.postMessage(JSON.stringify(samples.map(render)));
})();
