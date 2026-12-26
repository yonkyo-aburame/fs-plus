  // Sélecteur d'effort à la place du sélecteur de modèle : réglage officiel du compte (`gptReasoning`).
  // Les en-têtes d'accès de l'application restent en mémoire ici. Ils ne servent qu'à lire et
  // modifier ce réglage et à lire la liste des modèles, uniquement auprès de l'API France Student.
  (() => {
    const API = 'https://api.francestudent.org';
    // Un cran par niveau, le dernier est le mode infini.
    const LEVELS = [
      ['none', 'Aucun', 'None'],
      ['minimal', 'Minimal', 'Minimal'],
      ['low', 'Faible', 'Low'],
      ['medium', 'Moyen', 'Medium'],
      ['high', 'Élevé', 'High'],
      ['xhigh', 'Très élevé', 'Extra high'],
    ];
    const LAST = LEVELS.length - 1;
    const MAX = LEVELS[LAST][0];
    const RESET = 'medium';
    const nativeFetch = window.fetch.bind(window);
    let auth = null;
    let level = '';
    let saving = false;
    let failed = false;
    let latest = 0;
    let models = [];
    // Nom du modèle vers « fournisseur identifiant », pour choisir le logo.
    let providers = new Map();
    // Tracés de @lobehub/icons-static-svg 1.107.0 (licence MIT). Les marques restent à leurs propriétaires.
    const LOGOS = [
      [/openai|gpt/i, 'M9.205 8.658v-2.26c0-.19.072-.333.238-.428l4.543-2.616c.619-.357 1.356-.523 2.117-.523 2.854 0 4.662 2.212 4.662 4.566 0 .167 0 .357-.024.547l-4.71-2.759a.797.797 0 00-.856 0l-5.97 3.473zm10.609 8.8V12.06c0-.333-.143-.57-.429-.737l-5.97-3.473 1.95-1.118a.433.433 0 01.476 0l4.543 2.617c1.309.76 2.189 2.378 2.189 3.948 0 1.808-1.07 3.473-2.76 4.163zM7.802 12.703l-1.95-1.142c-.167-.095-.239-.238-.239-.428V5.899c0-2.545 1.95-4.472 4.591-4.472 1 0 1.927.333 2.712.928L8.23 5.067c-.285.166-.428.404-.428.737v6.898zM12 15.128l-2.795-1.57v-3.33L12 8.658l2.795 1.57v3.33L12 15.128zm1.796 7.23c-1 0-1.927-.332-2.712-.927l4.686-2.712c.285-.166.428-.404.428-.737v-6.898l1.974 1.142c.167.095.238.238.238.428v5.233c0 2.545-1.974 4.472-4.614 4.472zm-5.637-5.303l-4.544-2.617c-1.308-.761-2.188-2.378-2.188-3.948A4.482 4.482 0 014.21 6.327v5.423c0 .333.143.571.428.738l5.947 3.449-1.95 1.118a.432.432 0 01-.476 0zm-.262 3.9c-2.688 0-4.662-2.021-4.662-4.519 0-.19.024-.38.047-.57l4.686 2.71c.286.167.571.167.856 0l5.97-3.448v2.26c0 .19-.07.333-.237.428l-4.543 2.616c-.619.357-1.356.523-2.117.523zm5.899 2.83a5.947 5.947 0 005.827-4.756C22.287 18.339 24 15.84 24 13.296c0-1.665-.713-3.282-1.998-4.448.119-.5.19-.999.19-1.498 0-3.401-2.759-5.947-5.946-5.947-.642 0-1.26.095-1.88.31A5.962 5.962 0 0010.205 0a5.947 5.947 0 00-5.827 4.757C1.713 5.447 0 7.945 0 10.49c0 1.666.713 3.283 1.998 4.448-.119.5-.19 1-.19 1.499 0 3.401 2.759 5.946 5.946 5.946.642 0 1.26-.095 1.88-.309a5.96 5.96 0 004.162 1.713z'],
      [/anthropic|claude/i, 'M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z', '#D97757'],
      [/mistral/i, 'M3.428 3.4h3.429v3.428h3.429v3.429h-.002 3.431V6.828h3.427V3.4h3.43v13.714H24v3.429H13.714v-3.428h-3.428v-3.429h-3.43v3.428h3.43v3.429H0v-3.429h3.428V3.4zm10.286 13.715h3.428v-3.429h-3.427v3.429z'],
    ];
    let chip = null;
    let panel = null;

    const t = (fr, en) => (document.documentElement.lang.startsWith('en') ? en : fr);
    const name = (value) => {
      const found = LEVELS.find(([v]) => v === value);
      return found ? t(found[1], found[2]) : 'Effort';
    };
    // N'écrit que si le texte change, sinon l'observateur se relance sans fin.
    const write = (element, text) => {
      if (element.textContent !== text) element.textContent = text;
    };

    // Le sélecteur de modèle de l'application, cherché d'abord dans la zone de saisie.
    function modelButton() {
      const find = (selector) =>
        [...document.querySelectorAll(selector)].find(
          (b) => b !== chip && models.includes(b.textContent.trim()),
        );
      return find('main form button') ?? find('main button');
    }

    const modelName = () => modelButton()?.textContent.trim() ?? '';

    // Claude n'a pas de réglage d'effort dans l'API : il est simulé par une consigne ajoutée au message,
    // visible dans la conversation. « Moyen » n'ajoute rien. Le choix reste sur ce PC.
    const CLAUDE_STORE = 'fs-claude-effort';
    const HINTS = {
      none: ['réponds immédiatement et le plus brièvement possible, sans détailler.', 'answer right away, as briefly as possible, without details.'],
      minimal: ['réponds très brièvement, à l’essentiel.', 'answer very briefly, essentials only.'],
      low: ['réponds de façon concise, avec peu de réflexion.', 'answer concisely, with light reasoning.'],
      high: ['réfléchis soigneusement étape par étape et vérifie ta réponse.', 'think carefully step by step and check your answer.'],
      xhigh: ['réfléchis le plus longtemps et le plus rigoureusement possible, compare plusieurs approches et vérifie tout avant de répondre.', 'think as long and as rigorously as possible, compare approaches and verify everything before answering.'],
    };
    let claudeLevel = localStorage.getItem(CLAUDE_STORE) || RESET;

    const isClaude = () => /anthropic|claude/i.test(providers.get(modelName()) ?? '');
    const current = () => (isClaude() ? claudeLevel : level);

    function pick(value) {
      if (!isClaude()) return call(value);
      claudeLevel = value;
      localStorage.setItem(CLAUDE_STORE, value);
      show();
    }

    // Ajoute la consigne au message envoyé à un modèle Claude. Le reste de la requête est inchangé.
    function simulate(input, init) {
      try {
        const url = new URL(input?.url ?? input, location.href);
        const hint = HINTS[claudeLevel];
        const sends = url.origin === API && /^\/chats(\/[^/]+)?$/.test(url.pathname);
        if (!sends || !hint || init?.method?.toUpperCase() !== 'POST' || !isClaude()) return init;
        const body = JSON.parse(init.body);
 const key = body.initialContent ? 'initialContent' : 'content';
        if (!body[key]) return init;
 body[key] += `\n\n[${t('Consigne d’effort', 'Effort instruction')} : ${t(...hint)}]`;
        return { ...init, body: JSON.stringify(body) };
      } catch {
        return init;
      }
    }

    function showChip() {
      if (!chip) return;
      write(chip.querySelector('b'), modelName());
      // Logo du fournisseur du modèle choisi.
      const slot = chip.querySelector('i');
      const provider = providers.get(modelName()) ?? '';
      const [, mark = '', color = 'currentColor'] = LOGOS.find(([pattern]) => pattern.test(provider)) ?? [];
      if (slot.dataset.mark !== mark) {
 slot.dataset.mark = mark;
        slot.innerHTML = mark
   ? `<svg viewBox="0 0 24 24" fill="${color}" fill-rule="evenodd" aria-hidden="true"><path d="${mark}"/></svg>`
   : '';
      }
      write(chip.querySelector('span'), name(current()));
      chip.toggleAttribute('data-max', current() === MAX);
    }

    // Place le curseur et écrit le titre pour un cran donné.
    function paint(index, title) {
      panel.querySelector('input').value = index;
      panel.style.setProperty('--ratio', index / LAST);
      panel.toggleAttribute('data-max', index === LAST);
      write(panel.querySelector('.fs-title'), title);
    }

    // Jamais appelé par l'observateur : il remettrait le curseur en place pendant qu'on le déplace.
    function show() {
      showChip();
      if (!panel) return;
      const claude = isClaude();
      const index = LEVELS.findIndex(([v]) => v === current());
      let title = claude ? `${name(claudeLevel)} · ${t('simulé', 'simulated')}` : name(level);
      if (failed && !claude) title = t('Impossible, réessaie', 'Failed, try again');
      if (!auth && !claude) title = t('Accès non détecté', 'Access not detected');
      paint(index < 0 ? LEVELS.findIndex(([v]) => v === RESET) : index, title);
      const model = modelName();
      write(panel.querySelector('.fs-model'), model ? `${model} ›` : '');
      panel.toggleAttribute('data-off', !auth && !claude);
      for (const control of panel.querySelectorAll('input,.fs-reset')) {
        control.disabled = !claude && (!auth || saving);
      }
    }

    async function request(path, init = {}) {
      const headers = new Headers(auth);
      if (init.body) headers.set('content-type', 'application/json');
      const response = await nativeFetch(API + path, { ...init, headers });
      if (!response.ok) throw new Error(response.status);
      return response.json();
    }

    // Sans valeur : lit le réglage. Avec une valeur : l'enregistre.
    async function call(value) {
      const turn = ++latest;
      failed = false;
      if (value) {
 saving = true;
        level = value;
        show();
      }
      let result;
      try {
 const init = value
   ? { method: 'PATCH', body: JSON.stringify({ gptReasoning: value }) }
          : {};
 result = (await request('/user/instructions', init)).gptReasoning ?? '';
      } catch {
 result = null;
      }
      // Une demande plus récente a pris le relais.
      if (turn !== latest) return;
      saving = false;
      if (result === null) {
 failed = true;
        // Affiche de nouveau la valeur réellement enregistrée.
        if (value) {
   try {
     level = (await request('/user/instructions')).gptReasoning ?? '';
   } catch {
     level = '';
          }
 }
      } else {
 level = result;
      }
      show();
    }

    async function loadModels() {
      try {
 const agents = await request('/chats/agents');
 providers = new Map(agents.map((a) => [a.name, `${a.modelProvider} ${a.model}`]));
 models = agents.map((agent) => agent.name);
      } catch {
        // Sans la liste, le sélecteur de l'application reste affiché.
      }
      mount();
      show();
    }

    window.fetch = (input, init) => {
      try {
        const url = new URL(input?.url ?? input, location.href);
 const headers = new Headers(init?.headers ?? input?.headers);
 if (url.origin === API && headers.has('authorization')) {
   const first = !auth;
          // Le jeton est court : on garde toujours le dernier utilisé par l'application.
          auth = [...headers].filter(
     ([key]) => key === 'authorization' || key.startsWith('francestudent-'),
   );
   if (first) {
     call();
     loadModels();
          }
 }
      } catch {
 // La requête de l'application passe toujours, même si l'observation échoue.
      }
      return nativeFetch(input, simulate(input, init));
    };

    const close = () => {
      panel?.remove();
      panel = null;
    };

    // Au-dessus de la pastille, aligné sur son bord droit, sans sortir de la fenêtre.
    function place() {
      const box = chip.getBoundingClientRect();
      const width = panel.offsetWidth;
      const left = Math.min(Math.max(box.right - width, 8), innerWidth - width - 8);
      panel.style.left = `${left}px`;
      panel.style.bottom = `${innerHeight - box.top + 8}px`;
    }

    // Ouvre le choix du modèle de l'application, qui s'ouvre à l'appui ou au clic selon le composant.
    function moveUnder(x, y, bottom) {
      const MENUS = '[data-slot=model-picker-panel],[role=listbox],[role=menu]';
      const before = new Set(document.querySelectorAll(MENUS));
      let frames = 0;
      let last = '';
      // Attend que le menu soit apparu et que l'application ait fini de le placer.
      const step = () => {
 const menu = [...document.querySelectorAll(MENUS)].find((m) => !before.has(m));
        const box = menu?.getBoundingClientRect();
 const at = box ? `${box.left},${box.top},${box.height}` : '';
        const stable = box?.height && box.bottom > 0 && at === last;
        last = at;
 if (!stable) {
          if (++frames < 60) requestAnimationFrame(step);
   return;
        }
 // Le fond est souvent porté par un parent de la liste : on déplace le plus grand
 // conteneur qui a à peu près sa largeur, pour que tout suive ensemble.
        let root = menu;
        while (root.parentElement && root.parentElement !== document.body) {
          const around = root.parentElement.getBoundingClientRect();
          if (around.width > box.width + 40 || around.height > box.height + 160) break;
          root = root.parentElement;
        }
        const whole = root.getBoundingClientRect();
        const outer = whole.height ? whole : box;
 const left = Math.max(Math.min(x - outer.width / 2, innerWidth - outer.width - 8), 8);
        // Même bas que la fenêtre d'effort, en gardant le pointeur à l'intérieur.
        let top = Math.max(bottom - outer.height, 8);
        if (y < top + 8) top = Math.max(y - 40, 8);
        root.style.translate = `${left - outer.left}px ${top - outer.top}px`;
      };
      requestAnimationFrame(step);
    }

    function pickModel(event) {
      const { clientX: x, clientY: y } = event;
      const bottom = panel.getBoundingClientRect().bottom;
      const button = modelButton();
      close();
      if (!button) return;
      // Après le clic en cours, sinon le menu se referme aussitôt.
      setTimeout(() => {
 // Au clavier, il n'y a pas de pointeur à suivre.
        if (event.detail) moveUnder(x, y, bottom);
        button.dispatchEvent(
   new PointerEvent('pointerdown', { bubbles: true, button: 0, pointerType: 'mouse' }),
        );
 button.click();
      });
    }

    function open() {
      panel = document.createElement('div');
      panel.id = 'fs-effort-panel';
      // Pas de role=dialog : le verre de FS Plus restylerait la fenêtre.
      panel.setAttribute('role', 'group');
      panel.innerHTML = `
        <div class="fs-title"></div>
        <button type="button" class="fs-model"></button>
 <button type="button" class="fs-reset" title="${t('Revenir à Moyen', 'Reset to Medium')}">↺</button>
        <div class="fs-track">
          <div class="fs-fill"></div>
          <div class="fs-glow"></div>
          <div class="fs-dots">${'<i></i>'.repeat(LEVELS.length)}</div>
   <div class="fs-thumb"></div>
   <input type="range" min="0" max="${LAST}" step="1" aria-label="${t('Effort de raisonnement', 'Reasoning effort')}">
        </div>`;
      const range = panel.querySelector('input');
      range.addEventListener('input', () => {
 const index = Number(range.value);
        paint(index, name(LEVELS[index][0]));
      });
      // Un vrai choix seulement, pas un événement fabriqué par un script.
      range.addEventListener('change', (e) => e.isTrusted && pick(LEVELS[range.value][0]));
      panel.querySelector('.fs-reset').addEventListener('click', (e) => e.isTrusted && pick(RESET));
      panel.querySelector('.fs-model').addEventListener('click', pickModel);
      document.body.append(panel);
      show();
      place();
      // Les transitions ne démarrent qu'après la première position.
      const opened = panel;
      requestAnimationFrame(() => requestAnimationFrame(() => opened.setAttribute('data-ready', '')));
      if (auth) call();
    }

    function mount() {
      const form = [...document.querySelectorAll('main form')].pop();
      const send = form?.querySelector('button[type=submit]');
      if (!chip) {
        chip = document.createElement('button');
        chip.type = 'button';
 chip.id = 'fs-effort-chip';
        chip.innerHTML = '<i></i><b></b><span></span>';
        chip.addEventListener('click', () => (panel ? close() : open()));
      }
      const native = modelButton();
      // Remplace le sélecteur de modèle seulement s'il est reconnu dans la zone de saisie.
      const replaced = native && form?.contains(native) ? native : null;
      const next = replaced ?? send;
      if (next) {
        replaced?.setAttribute('data-fs-native', '');
        chip.toggleAttribute('data-alone', !replaced);
        if (chip.nextSibling !== next) next.before(chip);
      } else if (chip.isConnected) {
        chip.remove();
 close();
      }
      showChip();
    }

    const INFINITY = `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%235b2a9d' stroke-width='2' stroke-linecap='round'%3E%3Cpath d='M12 12c-2-2.7-3.5-4-5.500-4a4 4 0 1 0 0 8c2 0 3.500-1.300 5.500-4zm0 0c2 2.700 3.500 4 5.500 4a4 4 0 1 0 0-8c-2 0-3.500 1.300-5.500 4z'/%3E%3C/svg%3E")`;
    const SPARKS = [[8, 62], [17, 30], [26, 74], [33, 44], [45, 22], [52, 68], [61, 38], [70, 80], [79, 28], [86, 58]]
      .map(([x, y]) => `radial-gradient(circle at ${x}% ${y}%,#fffb 0 1px,transparent 1.5px)`)
      .join(',');
    const EASE = '.28s cubic-bezier(.3,1.25,.5,1)';

    // Le sélecteur de l'application reste en place, invisible : son menu s'ouvre au bon endroit.
    const CSS = `
      [data-fs-native]{width:0!important;min-width:0!important;padding:0!important;margin:0!important;border:0!important;overflow:hidden!important;opacity:0!important;pointer-events:none!important}
      #fs-effort-chip{display:inline-flex;align-items:center;gap:5px;align-self:center;flex:none;height:32px;margin-right:8px;padding:0 11px;border-radius:16px;background:#8882;font-size:13px;line-height:1;white-space:nowrap;cursor:pointer}
      #fs-effort-chip[data-alone]{margin-left:auto}
      #fs-effort-chip b{font-weight:500}
      #fs-effort-chip b:empty{display:none}
      #fs-effort-chip i{display:flex}
      #fs-effort-chip i:empty{display:none}
      #fs-effort-chip i>*{width:14px;height:14px}
      #fs-effort-chip span{opacity:.6;transition:color .25s}
      #fs-effort-chip[data-max] span{opacity:1;color:#b794f6}
      #fs-effort-panel{position:fixed;z-index:2147483647;box-sizing:border-box;width:236px;padding:10px 11px 11px;border-radius:14px;border:1px solid #fff1;background:#2b2b2b;color:#fff;text-align:center;line-height:1.3;box-shadow:0 8px 30px #0008;animation:fs-in .16s ease-out}
      @keyframes fs-in{from{opacity:0;transform:translateY(6px) scale(.97)}}
      #fs-effort-panel .fs-title{font-size:14px;font-weight:600;color:#8cc4ff;transition:color .25s}
      #fs-effort-panel[data-max] .fs-title{color:#b794f6}
      #fs-effort-panel .fs-model{font-size:12px;color:#aaa;cursor:pointer}
      #fs-effort-panel .fs-reset{position:absolute;top:8px;right:11px;font-size:15px;color:#aaa;cursor:pointer}
      #fs-effort-panel .fs-track{position:relative;height:22px;margin-top:8px;border-radius:11px;background:#454545}
      #fs-effort-panel .fs-track>*{position:absolute;top:0;height:22px}
      #fs-effort-panel .fs-fill{left:0;width:calc(22px + (100% - 22px) * var(--ratio));border-radius:11px;background:#0a84ff}
      #fs-effort-panel .fs-glow{left:0;width:100%;border-radius:11px;opacity:0;background:${SPARKS},linear-gradient(90deg,#6b4a9e,#8560bd 35%,#46267a 75%,#5a3792)}
      #fs-effort-panel[data-max] .fs-glow{opacity:1}
      #fs-effort-panel .fs-dots{left:9px;right:9px;display:flex;justify-content:space-between;align-items:center;transition:opacity .25s}
      #fs-effort-panel .fs-dots i{width:4px;height:4px;border-radius:50%;background:#fff7}
      #fs-effort-panel[data-max] .fs-dots{opacity:0}
      #fs-effort-panel .fs-thumb{left:calc((100% - 22px) * var(--ratio));width:22px;border-radius:50%;background:#fff;box-shadow:0 1px 5px #0007}
      #fs-effort-panel[data-max] .fs-thumb{background:${INFINITY} center/15px no-repeat,#fff}
      #fs-effort-panel input{left:0;width:100%;margin:0;opacity:0;cursor:pointer}
      #fs-effort-panel input::-webkit-slider-thumb{appearance:none;width:22px;height:22px}
      #fs-effort-panel input:disabled{cursor:default}
      #fs-effort-panel[data-off] .fs-track{opacity:.5}
      #fs-effort-panel .fs-track:has(input:focus-visible){outline:2px solid #8cc4ff;outline-offset:2px}
      #fs-effort-panel[data-ready] .fs-thumb{transition:left ${EASE}}
      #fs-effort-panel[data-ready] .fs-fill{transition:width ${EASE}}
      #fs-effort-panel[data-ready] .fs-glow{transition:opacity .35s}
      @media (prefers-reduced-motion:reduce){#fs-effort-panel,#fs-effort-panel *{animation:none!important;transition:none!important}}`;

    addEventListener('DOMContentLoaded', () => {
      const style = document.createElement('style');
      style.textContent = CSS;
      document.head.append(style);
      new MutationObserver(mount).observe(document.body, {
 childList: true,
        subtree: true,
        characterData: true,
      });
      document.addEventListener('pointerdown', (e) => {
        if (!panel?.contains(e.target) && !chip?.contains(e.target)) close();
      });
      document.addEventListener('keydown', (e) => e.key === 'Escape' && close());
      addEventListener('resize', close);
      mount();
    });
  })();
