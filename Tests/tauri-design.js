// Run in the native desktop WebView with isolated preferences, grants and documents.
(async () => {
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const q = (selector) => document.querySelector(selector);
  const state = () => window.snapshot;
  const doc = () => state().doc;
  const signal = (stage, code) => window.post('__qa', { stage, code, dpr: window.devicePixelRatio });
  const cmd = (action) => window.scidrawCanvas.command(action);
  const check = (ok, name) => {
    if (!ok)
      throw Error(
        [
          name,
          innerWidth,
          document.documentElement.lang,
          q('#problem')?.textContent,
          q('#toast')?.textContent,
        ].join(' '),
      );
  };
  async function until(f, label) {
    for (let i = 0; i < 240; i++) {
      if (f()) return;
      await wait(20);
    }
    check(false, label);
  }
  async function capture(name) {
    window.__scidrawCaptured = null;
    await wait(160);
    signal('capture-' + name);
    await until(() => window.__scidrawCaptured !== null, 'capture ' + name);
    check(window.__scidrawCaptured, name);
  }
  const fire = (el, name, data = {}) =>
    el.dispatchEvent(new MouseEvent(name, { bubbles: true, cancelable: true, ...data }));
  const key = (key, fields = {}) =>
    document.activeElement.dispatchEvent(
      new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key, ...fields }),
    );
  const tile = (name) => q('[data-tile="core.' + name + '"]');
  const active = () => doc().nodes.find((n) => n.id === state().selected[0]);
  const changed = async (name, fn) => {
    const old = doc().revision;
    fn();
    await until(() => doc().revision > old, name);
    await wait(55);
    check(doc().revision === old + 1, 'one history event ' + name);
  };
  function screen(x, y) {
    if (navigator.platform.startsWith('Win')) {
      const p = new DOMPoint(x, y).matrixTransform(q('#canvas').getScreenCTM());
      return { clientX: p.x, clientY: p.y };
    }
    const r = q('#canvas').getBoundingClientRect(),
      b = doc().boards[0];
    return { clientX: r.left + (r.width * x) / b.widthMm, clientY: r.top + (r.height * y) / b.heightMm };
  }
  function point(el, name, pos, keys = {}) {
    el.dispatchEvent(
      new PointerEvent('pointer' + name, {
        bubbles: true,
        cancelable: true,
        pointerId: 1,
        buttons: name === 'up' ? 0 : 1,
        ...pos,
        ...keys,
      }),
    );
  }
  function arm(name) {
    const el = tile(name);
    check(el, 'card ' + name);
    fire(el, 'click', { detail: 1 });
    check(
      q('#desk.draw-tool') && !q('#shape-cursor').hidden && q('#shape-cursor svg'),
      'armed cursor ' + name,
    );
  }
  function quick(name) {
    arm(name);
    const el = tile(name);
    fire(el, 'click', { detail: 2 });
    fire(el, 'dblclick', { detail: 2 });
  }
  function trace(name, a, b, shiftKey = false) {
    const el = q('#canvas');
    arm(name);
    point(el, 'down', screen(...a));
    point(el, 'move', screen(...b), { altKey: true, shiftKey });
    check(q('#sketch-ghost') && q('#placement'), 'preview ' + name);
  }
  function release(b) {
    point(window, 'up', screen(...b));
    check(q('#shape-cursor').hidden && !q('#sketch-ghost') && !q('#placement'), 'clean draw state');
  }
  function change(el, value) {
    el.value = String(value);
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }
  await until(() => state()?.doc && q('#canvas .edge'), 'start');
  signal('view-normal');
  await until(() => innerWidth === 1280, 'normal window');
  cmd('pageAdd');
  await until(() => q('#dialog[open] [data-action=pageConfirm]'), 'new drawing');
  await changed('blank page', () => q('#dialog [data-action=pageConfirm]').click());
  await until(
    () => doc().nodes.length === 0 && tile('shape') && tile('lib-circle') && tile('lib-square'),
    'empty page',
  );
  const rev = doc().revision;
  arm('shape');
  await wait(80);
  check(doc().revision === rev && !doc().nodes.length, 'single click must not insert');
  key('Shift', { shiftKey: true });
  check(q('#shape-cursor').dataset.locked === 'true', 'lock icon changes without mouse motion');
  document.activeElement.dispatchEvent(new KeyboardEvent('keyup', { key: 'Shift', bubbles: true }));
  check(q('#shape-cursor').dataset.locked === 'false', 'release Shift restores default');
  key('Escape');
  check(!q('#desk.draw-tool') && q('#shape-cursor').hidden, 'cancel armed tool');
  await changed('double click ellipse', () => quick('ellipse'));
  check(doc().nodes.length === 1 && active().type === 'core.ellipse', 'double click once');
  const defaultEllipse = active().frameMm;
  await changed('undo quick insert', () => cmd('undo'));
  check(!doc().nodes.length, 'undo insertion');
  arm('ellipse');
  point(q('#canvas'), 'down', screen(50, 30), { altKey: true });
  await changed('click to place without dragging', () => release([50, 30]));
  const placed = active().frameMm;
  check(
    doc().nodes.length === 1 && active().type === 'core.ellipse' &&
      placed.w === defaultEllipse.w && placed.h === defaultEllipse.h &&
      Math.abs(placed.x + placed.w / 2 - 50) < 0.3 && Math.abs(placed.y + placed.h / 2 - 30) < 0.3,
    'click places default size at pointer',
  );
  await changed('undo click placement', () => cmd('undo'));
  const emptyRevision = doc().revision;
  trace('shape', [18, 19], [61, 45]);
  point(window, 'cancel', screen(61, 45));
  release([61, 45]);
  await wait(80);
  check(doc().revision === emptyRevision && !doc().nodes.length, 'pointer cancellation discards pending shape');
  trace('shape', [18, 19], [61, 45]);
  await changed('create rectangle', () => release([61, 45]));
  const box = active().frameMm;
  if (navigator.platform.startsWith('Win')) {
    check(box.x === 18 && box.y === 19 && box.w === 43 && box.h === 26, 'exact mm ' + JSON.stringify(box));
  }
  check(
    Math.abs(box.w - 43) < 0.3 && Math.abs(box.h - 26) < 0.3 && !q('[data-aspect-lock]').checked,
    'free rectangle ' + JSON.stringify(box),
  );
  await until(() => tile('lib-circle')?.querySelector('svg path'), 'circle thumbnail');
  trace('lib-circle', [112, 49], [82, 31]);
  check(
    q('#sketch-ghost').getAttribute('viewBox') === tile('lib-circle').querySelector('svg').dataset.frame,
    'preview uses the original library viewport',
  );
  check(getComputedStyle(q('#canvas [data-grips]')).display === 'none', 'no old grips in drawing mode');
  await capture('sketch');
  await changed('create circle', () => release([82, 31]));
  const f = active().frameMm;
  check(
    Math.abs(f.w - f.h) < 0.01 && Math.abs(f.w - 30) < 0.3 && q('[data-aspect-lock]').checked,
    'circle ratio ' + JSON.stringify(f),
  );
  await changed('edit circle width', () => change(q('[data-field=w]'), 27));
  check(active().frameMm.h === 27, 'paired dimension');
  await changed('manual unlock', () => q('[data-aspect-lock]').click());
  await changed('edit unlocked width', () => change(q('[data-field=w]'), 32));
  check(active().frameMm.h === 27 && active().lockAspect === false, 'independent dimension');
  await changed('undo width', () => cmd('undo'));
  await changed('undo unlock', () => cmd('undo'));
  check(q('[data-aspect-lock]').checked, 'restore default lock');
  trace('lib-square', [24, 70], [64, 88], true);
  await changed('override with shift', () => release([64, 88]));
  check(Math.abs(active().frameMm.w - active().frameMm.h) > 12, 'temporary unlock');
  trace('block', [90, 70], [120, 90]);
  const count = doc().nodes.length;
  key('Escape');
  release([120, 90]);
  check(doc().nodes.length === count, 'abort on escape');
  await changed('one undo per drag', () => cmd('undo'));
  check(doc().nodes.length === 2, 'single undo removed created shape');
  await changed('redo after cancelling another gesture', () => cmd('redo'));
  const restored = doc().nodes[2];
  check(
    doc().nodes.length === 3 && restored.type === 'core.lib-square' &&
      Math.abs(restored.frameMm.w - restored.frameMm.h) > 12,
    'redo preserves temporary Shift geometry and omits cancelled shape',
  );
  await changed('undo restored square', () => cmd('undo'));
  const selectId = async (id) => {
    window.post('select', { ids: [id], pageId: state().activePage });
    await until(() => state().selected[0] === id && q('#canvas [data-rotate]'), 'select ' + id);
    await wait(55);
  };
  function dragHandle(sel, dx, dy, opts = {}) {
    const hit = q(sel);
    check(hit, 'handle ' + sel);
    const b = hit.getBoundingClientRect();
    const x = b.left + b.width / 2,
      y = b.top + b.height / 2;
    // A fractional CSS height can make the SVG a fraction of a pixel
    // narrower than its box. Drag through the same fraction of the drawing.
    const drawing = q('#canvas');
    const ratio = navigator.platform.startsWith('Win')
      ? (drawing.getScreenCTM().a * doc().boards[0].widthMm) / drawing.getBoundingClientRect().width
      : 1;
    const p = { clientX: x + dx * ratio, clientY: y + dy * ratio };
    point(hit, 'down', { clientX: x, clientY: y }, opts);
    point(window, 'move', p, opts);
    if (hit.hasAttribute('data-rotate') || hit.hasAttribute('data-skew'))
      check(q('#transform-measure:not([hidden])')?.textContent.includes('°'), 'live degrees');
    if (hit.hasAttribute('data-resize'))
      check(q('#transform-measure:not([hidden])')?.textContent.includes('mm'), 'live dimensions');
    point(window, 'up', p, opts);
    check(q('#transform-measure').hidden, 'measure removed on release');
  }
  await selectId(doc().nodes[1].id);
  await changed('circle corner handle', () => dragHandle('[data-resize="11"]', 30, 4, { altKey: true }));
  check(active().frameMm.w === active().frameMm.h && active().frameMm.w > 30, 'resize locked circle');
  await changed('undo locked corner', () => cmd('undo'));
  await changed('shift circle handle', () =>
    dragHandle('[data-resize="11"]', 30, 4, { altKey: true, shiftKey: true }),
  );
  check(
    active().frameMm.w > active().frameMm.h + 3 && q('[data-aspect-lock]').checked,
    'shift override is temporary',
  );
  await changed('undo free corner', () => cmd('undo'));
  const id = doc().nodes[0].id;
  await selectId(id);
  await changed('rotate handle', () => dragHandle('[data-rotate]', 50, 18, { shiftKey: true }));
  check(active().rotationDeg && active().rotationDeg % 15 === 0, 'angle snap ' + active().rotationDeg);
  const angle = active().rotationDeg;
  check(q('#canvas g[data-id="' + id + '"] [transform^="matrix("]'), 'rotated SVG');
  await changed('skew handle', () => dragHandle('[data-skew]', 10, 1));
  check(active().skewDeg < 0, 'skew');
  await changed('undo skew', () => cmd('undo'));
  check(!active().skewDeg && active().rotationDeg === angle, 'undo only skew');
  const vertex = () => q('#vertex-grips');
  cmd('vertices');
  await until(() => vertex() && !q('#vertex-panel').hidden, 'open vertex handles');
  check(vertex().querySelectorAll('[data-vertex]').length === 4, 'rectangle anchors');
  await changed('split segment', () => point(q('[data-divide="2"]'), 'down', screen(58, 32)));
  check(
    active().type === 'core.vector' &&
      active().id === id &&
      vertex().querySelectorAll('[data-vertex]').length === 5,
    'converted vector',
  );
  await changed('toggle curve', () => cmd('vertexCurve'));
  check(vertex().querySelectorAll('[data-control]').length === 2, 'two controls');
  const original = active().params.d;
  await changed('control motion', () => dragHandle('[data-control="1"]', -12, 8, { altKey: true }));
  check(
    active().params.d !== original && active().rotationDeg === angle,
    'curve changed in local coordinates',
  );
  await changed('drag vertex', () =>
    dragHandle('[data-vertex="2"]:not([data-control])', 16, -5, { altKey: true }),
  );
  await capture('vertex');
  await changed('nudge anchor', () => key('ArrowRight'));
  await changed('delete only anchor', () => key('Delete'));
  check(doc().nodes.length === 2 && vertex().querySelectorAll('[data-vertex]').length === 4, 'delete anchor');
  key('Escape');
  check(!vertex() && q('#vertex-panel').hidden, 'close vertex');
  await changed('undo vertex deletion', () => cmd('undo'));
  check(active().params.d.includes('C'), 'undo curve restored');
  await selectId(doc().nodes[1].id);
  const style = (id, value) => {
    const el = q('#' + id);
    check(el, 'missing field ' + id);
    if (typeof value === 'boolean') {
      if (el.checked !== value) el.click();
    } else {
      el.value = value;
      el.dispatchEvent(new Event('input', { bubbles: true }));
    }
  };
  const ready = () =>
    until(() => q('#dialog[open] #sci-result img')?.naturalWidth && !q('#sci-apply').disabled, 'draft ready');
  const apply = async (label) => {
    await ready();
    await changed(label, () => q('#sci-apply').click());
  };
  cmd('effects');
  await until(() => q('#fx-gradient') && !q('[data-sheet=effects]').hidden, 'effects tab');
  style('fx-gradient', true);
  style('fx-start', '#b7e9fb');
  style('fx-end', '#3671ce');
  style('fx-angle', '60');
  style('fx-opacity', '84');
  style('fx-shadow', true);
  style('fx-alpha', '28');
  await ready();
  await capture('effects');
  await apply('combine effects');
  const originalStyle = active().overrides;
  check(
    originalStyle.gradient.angle === 60 &&
      originalStyle.opacity === 0.84 &&
      originalStyle.shadow.opacity === 0.28,
    'effects saved',
  );
  await until(() => q('#canvas linearGradient') && q('#canvas g[opacity="0.84"]'), 'gradient and opacity');
  cmd('copyStyle');
  await wait(220);
  await selectId(id);
  await changed('copy effects', () => cmd('pasteStyle'));
  check(
    active().overrides.gradient.end === originalStyle.gradient.end &&
      active().overrides.shadow.x === originalStyle.shadow.x,
    'effect brush',
  );
  await changed('undo pasted effects', () => cmd('undo'));
  check(!active().overrides.gradient, 'undo paste');
  cmd('copyStyle');
  await wait(220);
  await selectId(doc().nodes[1].id);
  await changed('paste solid style', () => cmd('pasteStyle'));
  check(
    !active().overrides.gradient && !active().overrides.shadow && !active().overrides.opacity,
    'solid style clears matching effects',
  );
  await changed('undo solid style', () => cmd('undo'));
  check(active().overrides.gradient.end === originalStyle.gradient.end, 'undo restores original effects');
  await selectId(id);
  cmd('transform');
  await until(() => q('#fx-flipX') && !q('[data-sheet=transform]').hidden, 'transform tab');
  style('fx-flipX', true);
  style('fx-skewDeg', '10');
  await apply('combine transform');
  check(active().flipX && active().skewDeg === 10, 'flip skew');
  trace('shape', [66, 60], [124, 82]);
  await changed('another rectangle', () => release([124, 82]));
  if (navigator.platform.startsWith('Win')) {
    const rect = active().frameMm;
    check(rect.x === 66 && rect.y === 60 && rect.w === 58 && rect.h === 22, 'exact second rectangle');
  }
  cmd('appearance');
  await until(() => q('#style-fill'), 'open paint tab');
  style('style-fill', '#ebf8f2');
  style('style-accent', '#23745e');
  q('[data-tab=effects]').click();
  style('fx-radiusMm', '5');
  await apply('mix color and radius');
  check(active().overrides.radiusMm === 5 && active().overrides.fill === '#ebf8f2', 'rounding');
  const bar = () => q('#quickbar:not([hidden])');
  const popup = () => q('#context-actions:not([hidden])');
  const fast = (action) => q('#quickbar [data-quick="' + action + '"]').click();
  const context = (action) => q('#context-actions [data-quick="' + action + '"]').click();
  await until(() => bar() && q('#quickbar [data-quick=sampler]'), 'floating toolbar');
  const rectId = active().id;
  const movedX = active().frameMm.x;
  await changed('move', () => key('ArrowRight', { shiftKey: true }));
  await changed('relative repeat', () => key('F4'));
  check(Math.abs(active().frameMm.x - movedX - 2) < 0.01, 'repeat increments');
  fast('sampler');
  await until(() => q('#color-target:not([hidden]) [data-role=fill]'), 'activate fill sampler');
  const source = screen(95, 33);
  point(q('#canvas'), 'move', source);
  await until(() => q('#color-sample:not([hidden]) b')?.textContent?.startsWith('#'), 'live color');
  const color = q('#color-sample b').textContent;
  check(color !== '#FFFFFF' && color !== '#EBF8F2', 'sample artwork ' + color);
  await capture('sampler');
  await changed('apply sampled color', () => point(q('#canvas'), 'down', source));
  check(active().overrides.fill === color && active().id === rectId, 'sampled color went to selection');
  await until(bar, 'after sample');
  const openMenu = () => {
    const hit = q('#canvas g[data-id="' + rectId + '"]');
    fire(hit, 'contextmenu', { ...screen(100, 70), button: 2 });
    check(popup(), 'open contextual actions');
  };
  openMenu();
  await capture('designmenu');
  await changed('send to back', () => context('back'));
  check(doc().order[0] === rectId, 'order changed');
  await changed('undo stack change', () => cmd('undo'));
  check(doc().order.at(-1) === rectId, 'restore stacking');
  await until(bar, 'after undo');
  await changed('lock', () => fast('lockPosition'));
  check(active().locks.position && !q('[data-rotate]'), 'position lock hides transforms');
  await changed('unlock', () => fast('lockPosition'));
  await until(bar, 'unlocked');
  const r = bar().getBoundingClientRect(),
    handle = q('[data-rotate]').getBoundingClientRect();
  check(
    r.bottom < handle.top || r.top > handle.bottom || r.right < handle.left || r.left > handle.right,
    'quickbar obscures rotation handle',
  );
  await capture('design');
  const currentRevision = doc().revision;
  const settings = async (section) => {
    cmd('settings');
    await until(() => q('#dialog[open] [data-section=' + section + ']'), 'open settings ' + section);
    q('[data-section=' + section + ']').click();
    await wait(45);
  };
  const done = async () => {
    q('[data-pref=done]').click();
    await until(() => !q('#dialog[open]'), 'close settings');
    q('#desk').focus();
  };
  await settings('keys');
  const choose = () => q('[data-bind=sampler]');
  choose().click();
  await until(() => choose().getAttribute('aria-pressed') === 'true', 'recording shortcut');
  key('v', { code: 'KeyV' });
  await until(() => q('.key-warning')?.textContent.includes('选择'), 'shortcut conflict');
  key('Escape');
  await until(() => choose().getAttribute('aria-pressed') === 'false', 'stop recording');
  check(q('#dialog[open]') && choose().textContent === 'I', 'cancel recording');
  choose().click();
  await until(() => choose().getAttribute('aria-pressed') === 'true', 'recording shortcut');
  const windows = navigator.platform.startsWith('Win');
  const primary = windows ? {ctrlKey: true} : {metaKey: true};
  if (windows) {
    check(q('[data-bind=copyStyle]').textContent === 'Ctrl+Alt+C', 'Windows format key');
    check(q('[data-bind=ungroup]').textContent === 'Ctrl+Shift+G', 'Windows group key');
    key('y', { ctrlKey: true, code: 'KeyY' });
    await until(() => q('.key-warning')?.textContent.includes('系统'), 'reserved Windows redo');
  }
  key('s', { ...primary, code: 'KeyS' });
  await until(() => q('.key-warning'), 'reserved command');
  key('u', { code: 'KeyU' });
  await until(
    () => state().appPrefs.shortcuts.sampler === 'U' && choose().textContent === 'U',
    'new key in settings',
  );
  q('.pref-scroll').scrollTop = 0;
  await capture('shortcuts');
  q('[data-section=canvas]').click();
  await wait(45);
  q('[data-pref=quickbar]').click();
  await until(() => !state().appPrefs.quickbar, 'off quickbar');
  await done();
  await wait(80);
  check(!bar(), 'quickbar hidden');
  key('i', { code: 'KeyI' });
  key('u', { code: 'KeyU', isComposing: true });
  q('#query').focus();
  key('u', { code: 'KeyU' });
  await wait(80);
  check(!q('#desk.sampling'), 'old shortcut, IME, input cannot sample');
  q('#desk').focus();
  key('u', { code: 'KeyU' });
  await until(() => q('#color-target:not([hidden]) [data-role=fill]'), 'invoke custom sampler');
  key('Escape');
  await settings('keys');
  check(choose().textContent === 'U', 'saved shortcut');
  if (windows) {
    choose().click();
    await until(() => choose().getAttribute('aria-pressed') === 'true', 'recording Windows Ctrl');
    key('U', { ctrlKey: true, shiftKey: true, code: 'KeyU' });
    await until(
      () => state().appPrefs.shortcuts.sampler === 'Cmd+Shift+U' && choose().textContent === 'Ctrl+Shift+U',
      'display Windows modifier',
    );
    await done();
    key('u', { code: 'KeyU' });
    await wait(70);
    check(!q('#desk.sampling'), 'replaced sampler chord');
    key('U', { ctrlKey: true, shiftKey: true, code: 'KeyU' });
    await until(() => q('#color-target:not([hidden]) [data-role=fill]'), 'invoke Windows Ctrl shortcut');
    key('Escape');
    await settings('keys');
    check(choose().textContent === 'Ctrl+Shift+U', 'reopen Windows binding');
  }
  choose().click();
  await until(() => choose().getAttribute('aria-pressed') === 'true', 'recording shortcut');
  key('Backspace');
  await until(() => state().appPrefs.shortcuts.sampler === '', 'clear shortcut');
  q('[data-pref=resetKeys]').click();
  await until(
    () => !Object.keys(state().appPrefs.shortcuts).length && choose().textContent === 'I',
    'restore shortcuts',
  );
  q('[data-section=canvas]').click();
  await wait(45);
  q('[data-pref=quickbar]').click();
  await until(() => state().appPrefs.quickbar, 'on quickbar');
  await done();
  await until(bar, 'restore quickbar');
  check(doc().revision === currentRevision, 'settings do not change artwork');
  window.post('__qa', {
    stage: 'design-ok',
    dpr: window.devicePixelRatio,
    width: window.innerWidth,
    canvasWidth: q('#canvas').getBoundingClientRect().width,
  });
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
