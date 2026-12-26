// Suivi d'une génération en cours. L'application garde un indicateur « Réponse en cours »
// sur la conversation dans la barre latérale, et fait défiler le texte qui s'écrit.
// Quand on change de conversation, elle perd les deux : l'indicateur disparaît, et au
// retour plus rien ne défile. FS Plus suit les flux de conversation et remet les deux.
{
  const API = 'https://api.francestudent.org';
  const UUID = /^[0-9a-f-]{36}$/;
  const real = window.fetch;
  // Conversation -> heure du dernier signe de vie. `null` : la conversation est fermée
  // mais le serveur peut encore écrire.
  const active = new Map();
  const LIFE = 15 * 60 * 1000;
  const report = (e) => window.chrome.webview.postMessage('fsplus:report:suivi : ' + (e?.name ?? e));
  let pending = false;

  const mark = (id) => {
    if (UUID.test(id)) {
      active.set(id, Date.now());
      schedule();
    }
  };

  const unmark = (id) => {
    if (active.delete(id)) schedule();
  };

  // Un flux lu jusqu'au bout : la réponse est enregistrée. Coupé avant : le serveur continue.
  const watch = (res, id) => {
    let reader;
    try {
      reader = res.clone().body?.getReader();
    } catch {
      return;
    }
    if (!reader) return;
    (async () => {
      try {
        for (;;) {
          const { done } = await reader.read();
          if (done) {
            unmark(id);
            return;
          }
        }
      } catch {
        // Changement de conversation ou arrêt : on garde l'indicateur.
      }
    })();
  };

  // Nature d'un appel à l'API des conversations.
  const classify = (url, method) => {
    if (!url.startsWith(`${API}/chats/`)) return null;
    const path = url.slice(API.length).split('?')[0];
    if (method === 'POST' && path === '/chats/stream') return { kind: 'send' };
    let m = /^\/chats\/([0-9a-f-]{36})$/.exec(path);
    if (m) return { kind: method === 'POST' ? 'send' : 'open', id: m[1] };
    m = /^\/chats\/([0-9a-f-]{36})\/(stream|stream\/cancel)$/.exec(path);
    if (!m) return null;
    if (m[2] === 'stream/cancel') return method === 'POST' ? { kind: 'cancel', id: m[1] } : null;
    return method === 'GET' ? { kind: 'resume', id: m[1] } : null;
  };

  window.fetch = function (input, options) {
    const answer = real.apply(this, arguments);
    try {
      const url = typeof input === 'string' ? input : (input?.url ?? input?.href ?? '');
      const method = String(options?.method ?? input?.method ?? 'GET').toUpperCase();
      const call = classify(url, method);
      if (call) {
        let id = call.id;
        if (!id && call.kind === 'send') {
          try {
            id = JSON.parse(options?.body)?.chatId;
          } catch {}
        }
        if (id && UUID.test(id)) {
          if (call.kind === 'send') mark(id);
          if (call.kind === 'cancel') {
            return answer.then((res) => {
              if (res?.ok) unmark(id);
              return res;
            });
          }
          return answer.then(
            (res) => {
              if (call.kind === 'send' || call.kind === 'resume') {
                const sse = res.ok && res.body && /text\/event-stream/i.test(res.headers.get('content-type') ?? '');
                if (sse) {
                  if (call.kind === 'send') mark(id);
                  watch(res, id);
                } else {
                  // Envoi refusé (quota, erreur) ou aucune génération active : fini.
                  unmark(id);
                }
              } else if (call.kind === 'open' && res.ok) {
                // Conversation rouverte : une réponse assistant en dernier = génération finie.
                res.clone().json().then((chat) => {
                  const list = chat?.chatMessages;
                  const last = Array.isArray(list) ? list[list.length - 1] : null;
                  if (last && last.role !== 'user') unmark(id);
                }).catch(() => {});
              }
              return res;
            },
            (err) => {
              // Un envoi coupé par le changement de conversation continue sur le serveur.
              if (call.kind === 'send' && err?.name !== 'AbortError') unmark(id);
              throw err;
            },
          );
        }
      }
    } catch (e) {
      report(e);
    }
    return answer;
  };

  // --- Indicateur dans la barre latérale ---------------------------------------------
  const icon = () => {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    for (const [name, value] of Object.entries({
      viewBox: '0 0 24 24',
      fill: 'none',
      stroke: 'currentColor',
      'stroke-width': '2',
      'stroke-linecap': 'round',
    })) svg.setAttribute(name, value);
    const path = document.createElementNS(ns, 'path');
    path.setAttribute('d', 'M21 12a9 9 0 1 1-6.219-8.56');
    svg.append(path);
    return svg;
  };

  const spinner = (id) => {
    const mark = document.createElement('span');
    mark.setAttribute('data-fs-follow', id);
    mark.setAttribute('aria-hidden', 'true');
    mark.style.cssText =
      'position:absolute;top:6px;right:6px;display:flex;align-items:center;justify-content:center;' +
      'width:20px;height:20px;pointer-events:none;z-index:1;opacity:.6;color:inherit';
    const svg = icon();
    svg.style.width = '15px';
    svg.style.height = '15px';
    try {
      svg.animate([{ transform: 'rotate(0deg)' }, { transform: 'rotate(360deg)' }], {
        duration: 900,
        iterations: Infinity,
      });
    } catch {}
    mark.append(svg);
    return mark;
  };

  const draw = () => {
    const now = Date.now();
    for (const [id, at] of active) if (now - at > LIFE) active.delete(id);
    for (const node of document.querySelectorAll('[data-fs-follow]')) {
      if (!active.has(node.getAttribute('data-fs-follow'))) node.remove();
    }
    for (const id of active.keys()) {
      for (const link of document.querySelectorAll(`a[href="/chat/${id}"]`)) {
        const item = link.closest('li');
        if (!item) continue;
        // L'application montre déjà son propre indicateur (génération ouverte ou mobile).
        const own =
          item.querySelector('.animate-spin') ||
          [...item.querySelectorAll('button')].some((b) =>
            (b.getAttribute('aria-label') ?? '').startsWith('Réponse en cours'),
          );
        const mine = item.querySelector(':scope > [data-fs-follow]');
        if (own || link.getBoundingClientRect().width < 64) {
          mine?.remove();
          continue;
        }
        if (!mine) item.append(spinner(id));
      }
    }
    follow();
  };

  // --- Défilement du texte qui s'écrit ------------------------------------------------
  let box = null;
  let pinned = true;

  const onScroll = () => {
    if (box) pinned = box.scrollHeight - box.scrollTop - box.clientHeight <= 2;
  };

  const follow = () => {
    const preview = document.querySelector('[data-testid="message-assistant-loading"]');
    if (!preview) {
      if (box) box.removeEventListener('scroll', onScroll);
      box = null;
      pinned = true;
      return;
    }
    let next = preview.closest('.overflow-y-scroll');
    if (!next) {
      for (let e = preview.parentElement; e; e = e.parentElement) {
        const y = getComputedStyle(e).overflowY;
        if (y === 'auto' || y === 'scroll') {
          next = e;
          break;
        }
      }
    }
    if (!next) return;
    if (next !== box) {
      if (box) box.removeEventListener('scroll', onScroll);
      box = next;
      pinned = true;
      box.addEventListener('scroll', onScroll, { passive: true });
    }
    if (pinned && box.scrollHeight - box.scrollTop - box.clientHeight > 1) {
      box.scrollTop = box.scrollHeight;
    }
  };

  const schedule = () => {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      try {
        draw();
      } catch (e) {
        report(e);
      }
    });
  };

  const start = () => {
    const root = document.body;
    if (!root) {
      addEventListener('DOMContentLoaded', start, { once: true });
      return;
    }
    new MutationObserver(schedule).observe(root, {
      childList: true,
      subtree: true,
      characterData: true,
    });
  };
  start();
}
