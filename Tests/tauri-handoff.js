// Injected by the isolated debug host after the demo has loaded. The host
// verifies client.py and its direct MCP child before allowing test pairing.
(async () => {
  const state = () => window.snapshot;
  const query = (selector) => document.querySelector(selector);
  const signal = (stage) => window.post('__qa', { stage });
  const expect = (ok, message) => {
    if (!ok) throw Error(message);
  };
  async function wait(description, test) {
    const deadline = Date.now() + 45000;
    while (!test()) {
      expect(window.__scidrawMarker !== 'client-failed', '外部客户端失败，请检查 client.json');
      expect(Date.now() < deadline, '等待超时 ' + description + '，当前修订 ' + state()?.doc?.revision);
      await new Promise((resolve) => setTimeout(resolve, 40));
    }
  }
  const marker = (name) => wait(name, () => window.__scidrawMarker === name);
  function gesture(selector, dy = 0) {
    const target = query(selector);
    expect(target, '找不到画布对象 ' + selector);
    const box = target.getBoundingClientRect();
    const send = (el, type, offset) => el.dispatchEvent(new PointerEvent(type, {
      bubbles: true, cancelable: true, button: 0, pointerId: 1, pointerType: 'mouse',
      isPrimary: true, buttons: type === 'pointerup' ? 0 : 1, view: window,
      clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 + offset,
    }));
    send(target, 'pointerdown', 0);
    if (dy) send(window, 'pointermove', dy);
    send(window, 'pointerup', dy);
  }

  await wait('初始示例', () => state()?.doc?.revision === 0 && query('#canvas .edge'));
  expect(!state().enabled && !state().dirty && !state().filename, '需要独立的空闲示例工作区');
  const strip = state().doc.nodes.find((node) => node.type === 'core.strip')?.id;
  expect(strip, '初始示例缺少采样带');
  const selected = () => state().selected.length === 1 && state().selected[0] === strip;
  const field = () => query('[data-field="highlight"]');
  const verify = (highlight, revision) => wait('采样带 ' + highlight + ' 格，修订 ' + revision, () => {
    const node = state().doc.nodes.find((n) => n.id === strip);
    return state().doc.revision === revision && selected() &&
      node?.params.count === 25 && node.params.highlight === highlight && Number(field()?.value) === highlight;
  });
  async function undo(revision) {
    const button = () => query('[data-action="undo"]:not(:disabled)');
    await wait('撤销按钮', button);
    button().click();
    await verify(12, revision);
  }
  async function pair(kind) {
    await wait(kind + ' 配对请求', () => state().pending.length > 0);
    const [client] = state().pending;
    expect(state().pending.length === 1 && selected(), '意外的请求数量或选区');
    expect(/^(CLI|MCP)-[1-9]\d*-[a-f0-9]{12}$/.test(client) && client.startsWith(kind + '-'), '请求来源不符');
    if (!query('dialog[open]')) query('[data-action="agent"]').click();
    const allow = () => query('dialog[open] [data-action="allow"][data-client="' + client + '"]');
    await wait(kind + ' 授权卡片', allow);
    const button = allow();
    button.closest('.card').querySelector('select').value = 'apply';
    button.click();
    await wait(kind + ' 受限直改', () => state().access.some((a) => a.client === client && a.mode === 'apply'));
    query('dialog[open]')?.close();
  }

  // Exercise the actual canvas hit, inspector and undo button before starting
  // external edits. Each step must advance the document exactly once.
  window.post('select', { ids: [] });
  await wait('清空选区', () => !state().selected.length);
  gesture('#canvas [data-id="' + CSS.escape(strip) + '"]');
  await verify(12, 0);
  const input = field();
  input.focus();
  input.value = '10';
  input.dispatchEvent(new Event('change', { bubbles: true }));
  input.blur();
  await verify(10, 1);
  await undo(2);

  window.post('bridge', { enabled: true });
  await wait('开启本机桥接', () => state().enabled);
  signal('start-client');
  await pair('CLI');
  await marker('cli-ok');
  await verify(10, 3);
  await undo(4);
  signal('gui-undo');
  await pair('MCP');
  // The native driver minimizes before mcp-go and restores after mcp-ok.
  await marker('mcp-ok');
  await verify(10, 5);
  gesture('#canvas .edge', 30);
  await wait('调整连线折点', () => state().doc.revision === 6 && state().doc.edges[0].points.length > 0);
  signal('gui-move');
  await marker('done');
  expect(state().doc.revision === 6, '过期请求产生了额外的修订');
  window.post('bridge', { enabled: false });
  await wait('关闭本机桥接', () => !state().enabled && !state().access.length);
  signal('handoff-ok');
})().catch((err) => window.post('__qa', { stage: 'failed', error: String(err) + ' ' + err.stack }));
