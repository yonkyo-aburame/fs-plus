// Assemble le script ajouté au site officiel : effort de raisonnement et bouton Demander.
// Usage : node apps/script.mjs <fichier de sortie>
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

const read = (name) => readFileSync(new URL(`../loader/src/${name}`, import.meta.url), 'utf8');
const guard = (name) => `try {\n${read(name)}\n} catch (e) { console.warn('FS Plus', e); }\n`;
const script = `(() => {
  if (window.top !== window || location.origin !== 'https://ia.francestudent.org' || window.__fsPlus) return;
  window.__fsPlus = true;
  // Pas de composant natif ici : les messages destinés à Windows sont ignorés.
  window.chrome ??= {};
  window.chrome.webview ??= { postMessage() {}, addEventListener() {} };
  ${guard('effort.js')}${guard('quote.js')}})();
`;
const out = process.argv[2];
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, script);
