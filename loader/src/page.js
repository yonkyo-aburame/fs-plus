// Exécuté par WebView2 avant les scripts de l'application.
(() => {
  if (window.top !== window || !window.chrome?.webview || window.__fsPlus) return;
  window.__fsPlus = true;
  /*PC*/
  /*EFFORT*/
  /*QUOTE*/
  /*FOLLOW*/
  
  /*WORK*/
  /*MODULE*/
  // La page interdit le WebAssembly. Le module est déjà converti en JavaScript :
  // ce remplaçant, visible ici seulement, le donne au chargeur de wasm-bindgen.
  class Instance {
    constructor(exports) {
      this.exports = exports;
    }
  }
  const WebAssembly = {
    Instance,
    Module: class {},
    instantiate: async (_, imports) => new Instance(fsPlusModule(imports.wbg)),
  };
  /*GLUE*/
  const report = (e) => window.chrome.webview.postMessage('fsplus:report:page : ' + (e?.stack ?? e));
  const start = () => wasm_bindgen({ module_or_path: {} }).catch(report);
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', start);
  else start();
})();
