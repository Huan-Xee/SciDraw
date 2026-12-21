// Real WebKit or WebView2, native menus and a private QA workspace.
(async () => {
  const q = (selector) => document.querySelector(selector);
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  function check(value, detail) {
    if (!value) throw Error(document.documentElement.lang + ' ' + innerWidth + ' ' + detail);
  }
  async function until(ready, detail) {
    for (let n = 0; n < (detail === 'offline recognition' ? 900 : 250); ++n) {
      if (ready()) return;
      await wait(20);
    }
    check(
      false,
      [
        detail,
        q('#problem')?.textContent,
        q('#toast').textContent,
        q('#recognize-status')?.textContent,
        q('#recognize-source')?.value,
        q('#sci-apply')?.disabled,
        q('#sci-result img')?.naturalWidth,
      ].join(' '),
    );
  }
  const signal = (stage, code) => window.post('__qa', { stage, code });
  const act = (id, parent = '#bar') => q(parent + ' [data-action="' + id + '"]').click();
  async function capture(stage, code) {
    await wait(160);
    window.__scidrawCaptured = null;
    signal(stage, code);
    await until(() => window.__scidrawCaptured !== null, stage);
    check(window.__scidrawCaptured, stage);
  }
  async function resize(event, width) {
    signal(event);
    await until(() => innerWidth === width, 'resize');
    await wait(70);
  }
  const locales = [
    ['en', 'Smart guides', 'Diamond'],
    ['fr', 'Repères actifs', 'Losange'],
    ['de', 'Intelligente Hilfslinien', 'Raute'],
    ['es', 'Guías inteligentes', 'Rombo'],
    ['ja', 'スマートガイド', 'ひし形'],
    ['zh-Hant', '智慧對齊', '菱形'],
    ['zh-CN', '智能对齐', '菱形'],
  ];
  const picker = () => q('#ui-language');
  async function switchLanguage(code, menu) {
    if (menu) signal('language-menu', code);
    else {
      picker().value = code;
      picker().dispatchEvent(new Event('change', { bubbles: true }));
    }
    await until(() => document.documentElement.lang === code && picker().value === code, 'switch ' + code);
    signal('language-check', code);
  }
  const overflow = [];
  const untranslated = new Set();
  function checkLabels(sel) {
    if (!['en', 'fr', 'de', 'es'].includes(document.documentElement.lang)) return;
    for (const el of q(sel).querySelectorAll('*')) {
      // Names in the language picker and the trusted example code stay in their source language.
      if (el.closest('option[lang], #paper-prompt')) continue;
      const strings = [
        el.title,
        el.placeholder,
        el.getAttribute('aria-label'),
        ...Array.from(el.childNodes)
          .filter((n) => n.nodeType === Node.TEXT_NODE)
          .map((n) => n.textContent),
      ];
      for (const text of strings) {
        // The exact path supplied by the native host is data. The selected
        // install directory can contain Han characters in any UI language.
        if (el.tagName === 'CODE' && text === window.snapshot.cli) continue;
        if (typeof text === 'string' && /\p{Script=Han}/u.test(text)) {
          untranslated.add([sel, el.tagName, el.id, text.slice(0, 75)].join(' '));
        }
      }
    }
  }
  function fits(...selectors) {
    for (const sel of selectors) {
      const el = q(sel);
      check(el, sel);
      if (el.scrollWidth > el.clientWidth + 1) {
        const offenders = [...el.querySelectorAll('*')].filter(
          (x) => x.offsetWidth && x.getBoundingClientRect().right > el.getBoundingClientRect().right + 1,
        );
        overflow.push([
          document.documentElement.lang,
          innerWidth,
          sel,
          q('#dialog h2')?.textContent,
          el.scrollWidth,
          el.clientWidth,
          offenders.slice(0, 3).map((x) => x.tagName + '.' + x.className + ' ' + x.textContent.slice(0, 32)),
        ]);
      }
    }
  }
  function toolbar() {
    fits('#bar', 'footer', '#stage');
    const group = q('#bar .hgroup').getBoundingClientRect();
    const tools = q('#bar .tools').getBoundingClientRect();
    const last = q('#bar .header').getBoundingClientRect();
    check(
      group.right <= tools.left && tools.right <= last.left && last.right <= innerWidth,
      'toolbar groups overlap ' + [group.right, tools.left, tools.right, last.left, last.right],
    );
    check(
      q('.filename').offsetWidth > 12 && picker().offsetWidth > 35,
      'controls clipped ' + [q('.filename').offsetWidth, picker().offsetWidth],
    );
  }
  await until(() => window.snapshot?.doc && q('#canvas .edge') && picker(), 'initial view');
  check(document.documentElement.lang === 'en' && picker().options.length === 7, 'launch language');
  const doc = () => window.snapshot.doc;
  check(doc().title.startsWith('Multi-origin'), 'localized sample');
  const original = JSON.stringify(doc());
  const canvas = q('#canvas');
  const selection = window.snapshot.selected.join();
  await resize('view-normal', 1280);
  for (const [i, [code, smart, diamond]] of locales.entries()) {
    if (i) await switchLanguage(code, i % 2);
    check(q('[data-action=snap]').textContent === smart, 'toolbar');
    if (['en', 'fr', 'de', 'es'].includes(code)) {
      check(
        !/\p{Script=Han}/u.test(q('#canvas .edge').getAttribute('aria-label')),
        'connector accessibility label',
      );
      act('connect');
      const target = q('#canvas [data-port] title');
      check(target && !/\p{Script=Han}/u.test(target.textContent), 'port hint');
      act('pointer');
    }
    check(doc().title === q('.filename').textContent, 'title');
    check(q('#right [data-field=labelLocale]')?.value === 'en', 'artwork locale changed');
    check(
      q('#canvas') === canvas &&
        JSON.stringify(doc()) === original &&
        selection === window.snapshot.selected.join() &&
        !window.snapshot.dirty,
      'language changed drawing',
    );
    toolbar();
    fits('#right section', '#left section', '.catalog-links');
    for (const button of document.querySelectorAll('.catalog-links .packlink')) {
      const label = document.createRange();
      label.selectNodeContents(button.lastChild);
      check(label.getBoundingClientRect().height <= 21, 'wrapped link ' + button.textContent);
    }
    for (const label of document.querySelectorAll('.named .tile > span')) {
      check(label.scrollHeight <= label.clientHeight + 1, 'clipped tile ' + label.textContent);
    }
    for (const sel of ['#bar', '#left', '#right', 'footer', '#menu']) checkLabels(sel);
    await capture('language-preview', code);
    const query = q('#query');
    query.value = diamond;
    query.dispatchEvent(new Event('input', { bubbles: true }));
    const first = q('#tiles [data-tile]');
    check(
      first?.dataset.tile === 'core.lib-diamond' && first.getAttribute('aria-label') === diamond,
      'translated search ' + diamond,
    );
    query.value = '';
    query.dispatchEvent(new Event('input', { bubbles: true }));
    act('workshop');
    check(q('#dialog .sci-home > button'), 'research tools');
    fits('#dialog', '#dialog .body');
    checkLabels('#dialog');
    if (code === 'fr') await capture('capture-tools');
    act('close', '#dialog');
    act('plugins');
    const prompt = q('#paper-prompt').textContent;
    check(prompt.includes('checksums.json') && prompt.includes('SCIDRAW_EXAMPLE_BEGIN'), 'plugin prompt');
    if (['en', 'fr', 'de', 'es'].includes(code))
      check(
        !/\p{Script=Han}/u.test(prompt.split('# SCIDRAW_EXAMPLE_BEGIN')[0]),
        'untranslated plugin instructions',
      );
    fits('#dialog', '#dialog .body');
    checkLabels('#dialog');
    if (code === 'es') await capture('capture-prompt');
    act('close', '#dialog');
    for (const id of [
      'journal',
      'preflight',
      'palette',
      'aiDraw',
      'chart',
      'recognize',
      'photo',
      'versions',
      'appearance',
      'panels',
      'arrange',
      'agent',
      'pages',
    ]) {
      window.scidrawCanvas.command(id);
      await until(() => q('#dialog').open, id + ' dialog');
      await wait(45);
      if (id === 'aiDraw') {
        const examples = {
          en: 'First, prepare. Then analyze.',
          fr: 'Étape 1 : Préparer. Étape 2 : Analyser.',
          de: 'Zuerst prüfen, dann messen.',
          es: 'Primero medir, después analizar.',
          ja: 'まず、採取。次に、分析。',
          'zh-CN': '首先采集，然后分析。',
          'zh-Hant': '首先採集，然後分析。',
        };
        q('#sci-paper').value = examples[code];
        q('#sci-outline').click();
        await until(() => q('#sci-apply:enabled') && q('#sci-result img')?.naturalWidth, 'extract outline');
        const graph = JSON.parse(q('#sci-source').value);
        check(
          graph.nodes.length === 2 &&
            graph.edges.length === 1 &&
            graph.nodes.every((n) => examples[code].includes(n.label)),
          'offline steps',
        );
      }
      if (id === 'recognize') {
        check(
          q('#recognize-language')?.value === code && q('#recognize-language').options.length === 7,
          'recognition language',
        );
        q('#media-open').click();
        const installed = window.snapshot.ocrLanguages;
        if (Array.isArray(installed) && !installed.includes(code)) {
          // Verify that a missing system OCR pack is visible and that a
          // supported language can be selected without changing the UI.
          await until(() => q('#media-photo img')?.naturalWidth, 'PDF preview without OCR pack');
          check(q('#recognize-offline:disabled') && q('#recognize-support.warn')?.textContent,
            'unavailable OCR pack must not silently fall back');
          const select = q('#recognize-language');
          if (installed.length) {
            select.value = installed[0];
            select.dispatchEvent(new Event('change', {bubbles: true}));
            await until(() => q('#recognize-offline:enabled'), 'select installed OCR pack');
            check(document.documentElement.lang === code, 'OCR choice must not change UI language');
          }
          checkLabels('#dialog');
          fits('#dialog', '#dialog .body');
          act('close', '#dialog');
          continue;
        }
        await until(
          () => q('#recognize-offline:enabled') && q('#media-photo img')?.naturalWidth,
          'load test PDF',
        );
        q('#recognize-offline').click();
        await until(
          () => q('#sci-apply:enabled') && q('#sci-result img')?.naturalWidth,
          'offline recognition',
        );
        const graph = JSON.parse(q('#recognize-source').value);
        check(
          graph.nodes.length === 3 && graph.edges.length === 2,
          'recognition structure ' + JSON.stringify(graph),
        );
        const keyword = {
          en: 'Analysis',
          de: 'Ergebnis',
          es: 'Muestra',
          fr: 'Analyse',
          ja: '解析',
          'zh-CN': '分析',
          'zh-Hant': '分析',
        }[code];
        check(
          graph.nodes.some((n) => n.label.includes(keyword)),
          'recognized names ' + JSON.stringify(graph),
        );
        if (code === 'ja') await capture('capture-recognition');
      }
      checkLabels('#dialog');
      fits('#dialog', '#dialog .body');
      act('close', '#dialog');
    }
    for (const [event, width] of [
      ['view-min', 830],
      ['view-small', 900],
      ['view-compact', 981],
      ['view-tight', 1101],
      ['view-mid', 1121],
      ['view-labels', 1291],
      ['view-wide', 1401],
      ['view-expanded', 1500],
      ['view-normal', 1280],
    ]) {
      // The web view may extend beyond the screen when testing the widest toolbar.
      await resize(event, width);
      toolbar();
      if (code === 'de' && width === 830) await capture('capture-small');
      if (width === 830) {
        signal('language-pair');
        await until(() => q('#dialog[open] .agent-mode'), 'permissions dialog');
        const mode = q('.agent-mode');
        check(mode.value === 'preview' && q('.agent-write').hidden, 'default permissions');
        check(!q('.agent-permissions input:checked'), 'unexpected grant');
        mode.value = 'apply';
        mode.dispatchEvent(new Event('change', { bubbles: true }));
        await until(() => !q('.agent-write').hidden, 'show extra rights');
        check(q('.agent-permissions').querySelectorAll('label').length === 4, 'permissions');
        checkLabels('#dialog');
        fits('#dialog', '#dialog .body', '.agent-permissions');
        const allow = q('#dialog [data-action="allow"]');
        allow.scrollIntoView({ block: 'nearest' });
        await wait(42);
        check(allow.getBoundingClientRect().bottom <= innerHeight, 'cannot reach grant');
        act('deny', '#dialog');
        await until(() => !window.snapshot.pending.length && !q('#dialog .agent-mode'), 'deny');
        act('off', '#dialog');
        await until(() => !window.snapshot.enabled, 'bridge off');
        act('close', '#dialog');
      }
    }
  }
  const captions = () => doc().nodes.find((n) => n.type === 'core.strip').params;
  function setCaptions(code) {
    const field = q('#right [data-field=labelLocale]');
    field.value = code;
    field.dispatchEvent(new Event('change', { bubbles: true }));
  }
  setCaptions('zh-CN');
  await until(() => !('labelLocale' in captions()) && doc().revision === 1, 'original strip format');
  check(q('#canvas').textContent.includes('最近 12 项'), 'localized captions');
  act('undo');
  await until(() => captions().labelLocale === 'en' && doc().revision === 2, 'undo caption edit');
  check(q('#canvas').textContent.includes('12 recent'), 'previous captions restored');
  window.post('edit', {
    revision: doc().revision,
    pageId: window.snapshot.activePage,
    label: '原始标签',
    ops: [{ op: 'node.rename', id: doc().nodes[0].id, name: '未命名图稿' }],
  });
  await until(() => doc().revision === 3, 'first edit');
  const changed = JSON.stringify(doc());
  await switchLanguage('fr', true);
  check(
    window.snapshot.dirty && window.snapshot.undo && JSON.stringify(doc()) === changed,
    'dirty drawing or undo lost',
  );
  act('undo');
  await until(() => doc().revision === 4 && window.snapshot.redo, 'undo after language change');
  act('redo');
  await until(() => doc().revision === 5 && doc().nodes[0].name === '未命名图稿', 'redo user label');
  act('text');
  await until(() => doc().revision === 6, 'insert after switch');
  check(
    doc().nodes.some((n) => n.params.text === 'Double-cliquez pour modifier le texte'),
    'new text',
  );
  check(!overflow.length, JSON.stringify(overflow));
  check(!untranslated.size, JSON.stringify([...untranslated]));
  signal('languages-ok');
})().catch((e) => window.post('__qa', { stage: 'failed', error: String(e) + ' ' + e.stack }));
