// Minimal offline globals for the web-only sidebar. Skip the browser bootstrap and electron preload.
var urlParams = { offline: '1', local: '1', lang: 'en' },
  mxIsElectron = false,
  isLocalStorage = false,
  mxScriptsLoaded = false,
  mxWinLoaded = false,
  t0 = new Date();
function mxmeta() {}
function mxscript() {}
function mxinclude() {}
window.addEventListener('error', (e) =>
  window.webkit.messageHandlers.error.postMessage(
    [e.message, e.filename, e.lineno, e.error?.stack].join('\n'),
  ),
);
window.addEventListener('unhandledrejection', (e) =>
  window.webkit.messageHandlers.error.postMessage(String(e.reason)),
);
