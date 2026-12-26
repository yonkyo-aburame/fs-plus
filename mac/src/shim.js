// Pont entre la page et le composant natif macOS (WKWebView), même contrat que WebView2.
(() => {
  if (window.top !== window || window.chrome?.webview || window.__fsPlusShim) return;
  window.__fsPlusShim = true;
  const target = new EventTarget();
  window.chrome = window.chrome || {};
  window.chrome.webview = {
    postMessage(message) {
      try {
        window.webkit.messageHandlers.fsplus.postMessage(String(message));
      } catch {}
    },
    addEventListener(type, listener, options) {
      if (type === 'message') target.addEventListener('message', listener, options);
    },
    removeEventListener(type, listener, options) {
      if (type === 'message') target.removeEventListener('message', listener, options);
    },
  };
  window.__fsPlusDeliver = (data) => {
    try {
      target.dispatchEvent(new MessageEvent('message', { data }));
    } catch {}
  };
})();
