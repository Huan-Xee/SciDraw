'use strict';
// Reuse the existing fixtures, simulated clock, disk failures and assertions.
// All engine operations, including candidate geometry, are pure Rust.
// The old geometry routines are used only by the original test fixture helpers.
// The old document.js dispatcher is neither compiled nor called.
const fs = require('node:fs');
const vm = require('node:vm');
const suite = process.argv[2];

// Reserve stdout for JSON lines. Keep node:test reports on stderr.
process.stdout.write = process.stderr.write.bind(process.stderr);
function send(obj) {
  const data = Buffer.from(JSON.stringify(obj) + '\n');
  let start = 0;
  while (start < data.length) start += fs.writeSync(1, data, start, data.length - start);
}

function receive() {
  const blocks = [];
  // Lockstep: Rust sends exactly one line, then waits for a reply.
  while (true) {
    const block = Buffer.allocUnsafe(65536);
    const n = fs.readSync(0, block, 0, block.length);
    if (!n) throw new Error('Rust document host closed the pipe');
    blocks.push(block.subarray(0, n));
    if (block[n - 1] === 10) return JSON.parse(Buffer.concat(blocks).toString());
  }
}

let nextHost = 0;
const run = vm.runInContext;
vm.runInContext = function(source, context, options) {
  if (!['Tests/reference/document.js', 'document.js'].includes(options?.filename))
    return run(source, context, options);
  const host = ++nextHost;
  context.handleJSON = (input) => {
    send({host, now: context.Date?.now() ?? Date.now(), input: JSON.parse(input)});
    while (true) {
      const msg = receive();
      switch (msg.kind) {
        case 'return':
          return JSON.stringify(msg.value);
        case 'journal':
          send(context.nativeJournal(JSON.stringify(msg.doc)));
          break;
        case 'check':
          send(JSON.parse(context.nativeCheck(JSON.stringify(msg.scene))));
          break;
        default:
          throw new Error('Unexpected Rust callback');
      }
    }
  };
};
require('../../../Tests/' + suite + '.test.cjs');
