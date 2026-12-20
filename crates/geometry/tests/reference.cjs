// Regression oracle only. The 0.4 runtime has no JavaScript geometry engine.
const fs = require('node:fs');
const vm = require('node:vm');
const context = vm.createContext({ DiagramShapes: require('../../../packages/shapes/diagram.json') });
for (const file of ['geometry','common-shapes','library']) {
  vm.runInContext(fs.readFileSync(__dirname + '/../../../Tests/reference/' + file + '.js', 'utf8'), context);
}
const { G, ShapeLibrary: lib } = vm.runInContext('({ G, ShapeLibrary })', context);
function write(value) {
  const row = Buffer.from(JSON.stringify(value) + '\n');
  for (let offset = 0; offset < row.length;) {
    offset += fs.writeSync(1, row, offset, row.length - offset);
  }
}
for (const [i, item] of lib.items.entries()) {
  const node = G.makeNode(item, [5.125, 7.33], {}, 's', 'b1');
  if (i % 2) {
    node.params.title = '图形 ' + i;
    node.frameMm.w = 27.1;
    node.frameMm.h = 15.3;
    node.overrides = { accent:'#123456', fill:'#BBCDEE', size:11, weight:600 };
  }
  write([item, lib.thumb(item.type), node, G.nodeParts(node)]);
}
for (const item of G.catalog([])) {
  const node = G.makeNode(item, [27.1, 10.15], {}, 's', 'b1');
  for (const size of [6,8,11,19]) {
    node.overrides = { size, accent:'#123456' };
    write([item,null,node,G.nodeParts(node)]);
  }
  if (item.type !== 'core.math') continue;
  for (const text of [
    '\\frac{a_{1}}{b^2} - \\alpha \\pm \\beta',
    'x^2_{i} + {MW} + z^{i}_{jk}',
    '\\sum_{i=0}^{\\infty}\\frac{\\gamma}{\\frac{1}{2}}',
    '\\theta\\mu\\sigma\\Sigma\\Delta\\pi\\lambda\\times\\cdot\\le\\ge\\rightarrow',
  ]) {
    node.params.text = text;
    write([item,null,node,G.nodeParts(node)]);
  }
}
