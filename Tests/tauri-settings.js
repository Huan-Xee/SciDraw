// Real macOS controls and WebKit. No preferences, grants or models outside the private QA host.
(async () => {
  const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
  const q = selector => document.querySelector(selector);
  const prefs = () => window.snapshot.appPrefs;
  const root = () => q('#dialog[open] #settings-page');
  const item = key => q('[data-pref="' + key + '"]');
  const signal = (stage, code) => window.post('__qa', { stage, code });
  const cmd = action => window.scidrawCanvas.command(action);
  const check = (ok, name) => {
    if (!ok) throw Error([name, innerWidth, document.documentElement.lang, q('#problem')?.textContent, q('#toast')?.textContent].join(' '));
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
    signal('capture-settings' + name);
    await until(() => window.__scidrawCaptured !== null, 'capture ' + name);
    check(window.__scidrawCaptured, name);
  }
  async function close() {
    if (root()) item('done').click();
    else q('#dialog').close();
    await until(() => !q('#dialog[open]') && !q('#settings-page'), 'dismiss page');
    await wait(30);
  }
  async function open() {
    q('footer [data-action=settings]').click();
    await until(root, 'open page');
  }
  async function tab(name) {
    q('[data-section="' + name + '"]').click();
    await until(() => q('[data-section="' + name + '"][aria-selected=true]'), 'tab ' + name);
    await wait(35);
  }
  function set(el, value, commit = true) {
    if (el instanceof HTMLInputElement) {
      el.focus();
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(el, String(value));
      el.dispatchEvent(new Event('input', { bubbles: true }));
      if (commit) el.blur();
    } else {
      el.value = String(value);
      el.dispatchEvent(new Event('change', { bubbles: true }));
    }
  }
  function layout(lang, page) {
    for (const label of ['footer','#dialog','.prefs','.pref-scroll','.pref-bottom','.pref-sidebar','.pref-main']) {
      const el = q(label);
      check(el.scrollWidth <= el.clientWidth + 1, [page, label, el.scrollWidth, el.clientWidth].join(' '));
    }
    const modal = q('#dialog').getBoundingClientRect();
    const button = item('done').getBoundingClientRect();
    check(modal.top >= 0 && modal.bottom <= innerHeight + 1 && button.bottom <= modal.bottom, 'settings clipped');
    const footprint = q('footer [data-action=settings]').getBoundingClientRect();
    check(footprint.width > 20 && footprint.right <= innerWidth, 'gear not accessible');
    for (const el of root().querySelectorAll('button, .pref-copy, .pref-row, .pref-links, .pref-box')) {
      check(el.scrollWidth <= el.clientWidth+1 && el.scrollHeight <= el.clientHeight+1, page+' cut off '+el.textContent.slice(0,62));
    }
    if (['en','fr','de','es'].includes(lang)) {
      for(const el of root().querySelectorAll('*')) {
        if (el.matches('option[lang]')) continue;
        const strings=[el.title,el.getAttribute('aria-label'),el.placeholder,
          ...Array.from(el.childNodes).filter(n=>n.nodeType===3).map(n=>n.textContent)];
        check(!strings.some(s=>typeof s==='string' && /\p{Script=Han}/u.test(s)), 'untranslated '+strings.join(' ').slice(0,100));
      }
    }
  }

  await until(() => window.snapshot?.doc && q('#canvas .edge'), 'start');
  signal('view-normal');
  await until(() => innerWidth === 1280, 'normal window');
  const original = JSON.stringify(window.snapshot.doc);
  const selection = window.snapshot.selected.join();
  const canvas = q('#canvas');
  const before = JSON.stringify(prefs());
  check(!window.snapshot.enabled && prefs().theme==='system' && prefs().startup==='sample', 'default settings');
  const popup=()=>q('#update-dialog[open]');
  async function chooseUpdate(name) {
    await until(popup,'update offer');
    check(popup().textContent.includes('99.0.0') && popup().textContent.includes(prefs().version),'release versions');
    const actions=popup().querySelectorAll('[data-update]');
    check(actions.length===3 && Array.from(actions).every(button=>button.scrollWidth<=button.clientWidth+1),'update actions');
    popup().querySelector('[data-update="'+name+'"]').click();
    await until(()=>!popup(),'save update preference');
  }
  await until(popup,'launch update');
  await capture('-update');
  await chooseUpdate('skip');
  window.receive('checkUpdate',null);
  await wait(150);
  check(!popup(),'skipped version came back');
  signal('settings-menu','settings');
  await until(root, 'native menu');
  item('updates').click();
  await chooseUpdate('today');
  item('updates').click();
  await chooseUpdate('install');
  await until(()=>q('#problem').textContent.includes('浏览器'),'download handoff');
  check(JSON.stringify(window.snapshot.doc)===original && !window.snapshot.enabled,'update changed workspace');
  layout('zh-CN','general');
  await capture('');
  q('[name=pref-theme][value=dark]').click();
  await until(() => prefs().theme==='dark' && document.documentElement.dataset.theme==='dark', 'dark');
  check(getComputedStyle(document.documentElement).getPropertyValue('--paper').trim()==='#24272d', 'dark palette');
  await capture('-dark');
  q('[name=pref-theme][value=light]').click();
  await until(() => prefs().theme==='light' && document.documentElement.dataset.theme==='light', 'light');
  set(item('startup'),'blank');
  await until(() => prefs().startup==='blank' && item('startup').value==='blank', 'blank next launch');
  item('compact').click();
  await until(() => prefs().compact && innerWidth<1200, 'compact window');
  signal('settings-menu','compact');
  await until(() => !prefs().compact && innerWidth>1200, 'regular window');
  signal('view-normal');
  await until(() => innerWidth === 1280, 'normal window');
  await tab('canvas');
  await capture('-canvas');
  set(item('widthMm'),85.5);
  await until(() => prefs().widthMm===85.5, 'default width');
  set(item('heightMm'),135);
  await until(() => prefs().heightMm===135, 'default height');
  set(item('heightMm'),5);
  await until(() => item('heightMm').value==='135' && q('#problem').textContent, 'invalid height');
  check(prefs().heightMm===135,'invalid size persisted');
  for (const id of ['smart','rulers','visible','snap']) {
    const before=item(id).getAttribute('aria-checked');
    item(id).click();
    await until(()=>item(id).getAttribute('aria-checked')!==before,'toggle '+id);
  }
  set(item('step'),2.5);
  await until(() => q('#grid-step').value==='2.5', 'step in grid menu');
  check(!q('#grid-visible').checked && !q('#rulers-visible').checked, 'visibility');
  check(q('#bar [data-action=snap]').getAttribute('aria-checked')==='false' && q('#bar [data-action=gridSnap]').getAttribute('aria-checked')==='true','toolbar sync');
  signal('settings-menu','rulers');
  signal('settings-menu','step2');
  await until(() => item('step').value==='2' && item('rulers').getAttribute('aria-checked')==='true','native grid updates');
  await tab('export');
  q('[name=pref-format][value=png]').click();
  set(item('pngPpi'),300);
  await until(() => prefs().exportFormat==='png' && prefs().pngPpi===300, 'export settings');
  await capture('-export');
  await tab('ai');
  await capture('-ai');
  const text='paper-"a"&b';
  for (const [field,value] of [['textModel',text],['textPort',12345],['visionModel','vision-2'],['visionPort',17323]]) {
    set(item(field), value);
    await until(()=>prefs()[field]===value,'model setting '+field);
  }
  set(item('textModel'),'bad\tmodel');
  await until(()=>item('textModel').value===text && q('#problem').textContent, 'control in model name');
  set(item('textPort'),65536);
  await until(() => item('textPort').value==='12345' && q('#problem').textContent, 'invalid port');
  check(prefs().textPort===12345,'invalid port persisted');
  item('copy').click();
  await until(()=>q('#problem').textContent.includes('MCP') && q('#problem.positive'), 'private clipboard');
  check(!window.snapshot.enabled,'bridge accidentally started');
  item('agent').click();
  await until(()=>q('#dialog[open] [data-action=on]'), 'permissions panel');
  await close();
  for (const [name, selector, test] of [
    ['new','#newWidth',()=>q('#newWidth').value==='85.5' && q('#newHeight').value==='135'],
    ['export','#format',()=>q('#format').value==='png' && q('#ppi').value==='300' && !q('#ppi').hidden && !q('#png-summary').hidden],
    ['aiDraw','#sci-model',()=>q('#sci-model').value===text && q('#sci-port').value==='12345'],
    ['recognize','#recognize-model',()=>q('#recognize-model').value==='vision-2' && q('#recognize-port').value==='17323'],
  ]) {
    cmd(name);
    await until(()=>q('#dialog[open] '+selector), 'open '+name);
    check(test(),name+' preferences did not propagate');
    if (name==='new') {
      cmd('settings');
      await wait(40);
      check(q('#newWidth') && test() && !root(), 'covered the current dialog');
    }
    await close();
  }
  q('[data-action=file]').click();
  q('#menu [data-action=settings]').click();
  await until(root, 'file menu');
  check(item('textModel'), 'last page not restored');
  set(item('textModel'),'qwen3:8b', false);
  q('[data-section=general]').dispatchEvent(new PointerEvent('pointerdown',{ bubbles: true }));
  await tab('general');
  await until(()=>prefs().textModel==='qwen3:8b', 'unsaved input on tab switch');
  set(item('language'),'system');
  await until(()=>prefs().automaticLanguage && item('language').value==='system','system language');
  signal('view-min');
  await until(()=>innerWidth===830, 'min size');
  for (const code of ['en','de','fr','ja','es','zh-Hant','zh-CN']) {
    set(item('language'),code);
    await until(()=>document.documentElement.lang===code && item('language').value===code && q('#ui-language').value===code, 'language '+code);
    signal('language-check',code);
    if (code === 'en') {
      item('updates').click();
      await until(popup,'English update offer');
      check(!/\p{Script=Han}/u.test(popup().textContent),'English update copy');
      await capture('-update-en');
      popup().querySelector('[aria-label="Close"]').click();
      await until(()=>!popup(),'dismiss update');
    }
    for (const page of ['general','canvas','export','ai']) {
      await tab(page);
      layout(code,page);
      if (code==='de' && page==='ai') await capture('-de');
      if (code==='fr' && page==='canvas') await capture('-fr');
      if (code==='en' && page==='general') await capture('-en');
      if (code==='zh-CN' && page==='general') await capture('-small');
    }
    await tab('general');
  }
  item('reset').click();
  await until(()=>item('cancel'),'confirm');
  item('cancel').click();
  check(prefs().textPort===12345, 'cancel reset');
  await until(()=>item('reset'),'reset available');
  item('reset').click();
  await until(()=>item('confirm'),'confirm again');
  item('confirm').click();
  await until(()=>JSON.stringify(prefs())===before && window.snapshot.snapEnabled && window.snapshot.gridPrefs.visible && !window.snapshot.gridPrefs.snap,'restore defaults');
  check(!window.snapshot.enabled && window.snapshot.gridPrefs.step===5,'bridge or grid reset');
  await close();
  const modifier = navigator.userAgent.includes('Windows') ? {ctrlKey:true} : {metaKey:true};
  document.body.dispatchEvent(new KeyboardEvent('keydown',{key:',',...modifier,bubbles:true}));
  await until(root,'command comma');
  document.body.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));
  await until(()=>!q('#dialog[open]'), 'escape');
  check(q('#canvas')===canvas && JSON.stringify(window.snapshot.doc)===original && window.snapshot.selected.join()===selection && !window.snapshot.dirty,'artwork changed');
  check(!window.snapshot.undo, 'undo history changed');
  for (const link of ['help','plugins']) {
    await open();
    item(link).click();
    await until(()=>q('#dialog[open] .body') && !root(), 'jump to '+link);
    check(link==='help' ? q('#dialog .note') : q('#dialog [data-action=install]'), 'wrong link '+link);
    await close();
  }
  const doc = window.snapshot.doc;
  window.post('edit', { revision: doc.revision, pageId: window.snapshot.activePage,
    label: 'local settings test', ops: [{ op: 'node.rename', id: doc.nodes[0].id, name: 'Keep this name' }] });
  await until(()=>window.snapshot.dirty && window.snapshot.undo, 'edit before preferences');
  const edited = JSON.stringify(window.snapshot.doc);
  await open();
  await tab('general');
  set(item('startup'),'blank');
  await until(()=>prefs().startup==='blank','setting on edited drawing');
  cmd('undo');
  await wait(80);
  check(JSON.stringify(window.snapshot.doc)===edited && window.snapshot.dirty && window.snapshot.undo,'menu undo behind modal');
  item('reset').click();
  await until(()=>item('confirm'), 'last reset');
  item('confirm').click();
  await until(()=>prefs().startup==='sample','reset on edited drawing');
  await close();
  check(JSON.stringify(window.snapshot.doc)===edited && window.snapshot.dirty && window.snapshot.undo,'lost drawing or undo state');
  cmd('undo');
  await until(()=>window.snapshot.redo && window.snapshot.doc.nodes[0].name===doc.nodes[0].name, 'undo after preferences');
  signal('settings-ok');
})().catch(e=>window.post('__qa',{stage:'failed',error:String(e)+' '+e.stack}));
