// Contrôle du PC : l'IA lance `fsplus ...` avec run_command, un outil de l'application.
// FS Plus y répond lui-même, puis joint la capture comme image au message suivant.
// Le jeton du compte reste dans la page.
{
  const API = 'https://api.francestudent.org';
  const NOTE =
    '\n\n(FS Plus est installé sur mon PC et j\'ai activé son contrôle du PC. Ton outil run_command ' +
    'lance les commandes sur ce PC : avec la commande `fsplus`, tu peux voir mon écran et utiliser ' +
    'ma souris et mon clavier. Si ma demande en a besoin, `fsplus help` explique comment faire.)';
  const DAY = 86400;
  const real = window.fetch;
  const bridge = window.chrome.webview;
  const waiting = new Map();
  const captures = new Map();
  const told = new Set();
  let ready = false;
  let serial = 0;

  bridge.addEventListener('message', ({ data }) => {
    if (typeof data !== 'string') return;
    if (data.startsWith('fsplus:control:')) {
      ready = data.startsWith('fsplus:control:ready');
      if (!ready) told.clear();
    } else if (data.startsWith('fsplus:pc:')) {
      const answer = JSON.parse(data.slice(10));
      waiting.get(answer.id)?.(answer);
      waiting.delete(answer.id);
    }
  });

  const upload = async (image, name) => {
    const { accessToken } = await window.__TAURI_INTERNALS__.invoke('desktop_session');
    const bytes = Uint8Array.from(atob(image), (c) => c.charCodeAt(0));
    const form = new FormData();
    form.append('file', new File([bytes], name, { type: 'image/jpeg' }));
    const life = new URLSearchParams({
      'expires_after[anchor]': 'created_at',
      'expires_after[seconds]': DAY,
    });
    const answer = await real(`${API}/filesv2?${life}`, {
      method: 'POST',
      headers: { authorization: `Bearer ${accessToken}` },
      body: form,
    });
    if (!answer.ok) throw new Error(`réponse ${answer.status}`);
    return (await answer.json()).id;
  };

  const run = async (command) => {
    const id = ++serial;
    const { ok, text, image } = await new Promise((done) => {
      waiting.set(id, done);
      bridge.postMessage(`fsplus:pc:${id}|${command}`);
    });
    let output = text;
    if (image) {
      const name = `fsplus-${Date.now()}-${id}.jpg`;
      try {
        captures.set(name, await upload(image, name));
        output += `\nScreenshot attached as an image: ${name}`;
      } catch (e) {
        bridge.postMessage(`fsplus:report:capture non envoyée : ${e.message}`);
        output += '\nThe screenshot could not be sent. Retry with: fsplus screenshot';
      }
    }
    return { output, isError: !ok };
  };

  // Message vers une conversation : consigne au premier, captures avec les résultats d'outils.
  const prepare = (url, options) => {
    const path = url.slice(API.length).split('?')[0];
    if (!/^\/chats\/(stream|[0-9a-f-]{36})$/.test(path)) return options;
    const body = JSON.parse(options.body);
    if (body.toolResults?.length) {
      const files = [];
      for (const [name, file] of captures) {
        if (body.toolResults.some((r) => r.output?.includes(name))) {
   files.push(file);
   captures.delete(name);
        }
      }
      if (!files.length) return options;
      body.files = [...(body.files ?? []), ...files];
    } else {
      const chat = path === '/chats/stream' ? body.chatId : path.slice(7);
      const field = path === '/chats/stream' ? 'initialContent' : 'content';
      // Un nouveau message lève l'arrêt demandé avec le bouton ou Échap.
      if (body[field]) bridge.postMessage('fsplus:control:resume');
      const able = ready && body.clientTools?.includes('run_command');
      if (!able || told.has(chat) || !body[field]) return options;
      told.add(chat);
      body[field] += NOTE;
    }
    return { ...options, body: JSON.stringify(body) };
  };

  window.fetch = function (input, options) {
    const url = typeof input === 'string' ? input : (input?.href ?? '');
    if (options?.method === 'POST' && typeof options.body === 'string') {
      try {
        if (url.endsWith('/desktop_tools_run') && url.includes('ipc')) {
          const call = JSON.parse(options.body);
          const command = call.arguments?.command?.trim() ?? '';
   if (call.name === 'run_command' && /^fsplus(\s|$)/i.test(command)) {
     return run(command).then((result) =>
       new Response(JSON.stringify(result), {
         headers: { 'content-type': 'application/json', 'Tauri-Response': 'ok' },
}),
     );
   }
 } else if (url.startsWith(`${API}/chats/`)) {
   return real.call(window, input, prepare(url, options));
        }
      } catch (e) {
 // La demande d'origine part telle quelle.
        bridge.postMessage(`fsplus:report:contrôle du PC : ${e.name}`);
      }
    }
    return real.apply(window, arguments);
  };
}
