'use strict';

const { call } = require('./canvas-runtime.cjs');
const board = { id: 'b1', widthMm: 100, heightMm: 60 };
const block = call('catalog', []).find(c => c.type === 'core.block');
const node = (id, at, title = id) => call('makeNode', block, at, { title }, id, board.id);

function drawing() {
  const left = node('left', [5, 9], '论文 <script> & "θ"');
  const right = node('right', [70, 31]);
  right.locks.position = true;
  const link = { id: 'link', from: ['left', 'out'], to: ['right', 'in'], points: [[50, 18]] };
  return { boards: [board], nodes: [left, right], edges: [link], order: ['left', 'right'] };
}

// 15 rows of 20 blocks, with a connector between each pair of neighbours.
function linkedBoard() {
  const nodes = Array.from({ length: 300 }, (_, i) =>
    node('n' + i, [5 + (i % 20) * 40, 5 + Math.floor(i / 20) * 24]));
  const edges = [];
  for (let i = 0; i < nodes.length; i++) {
    if (i % 20 === 19) continue;
    edges.push({ id: 'e' + i, from: ['n' + i, 'out'], to: ['n' + (i + 1), 'in'], points: [] });
  }
  return {
    boards: [{ ...board, widthMm: 900, heightMm: 400 }],
    nodes, edges, order: nodes.map(n => n.id),
  };
}

module.exports = { board, block, node, drawing, linkedBoard };
