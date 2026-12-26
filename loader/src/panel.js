// Panneau du mode Work : Changes, Files, Browse et Actions à droite, Terminal sous le chat.
// Tout texte venant d'un fichier, d'un site ou du terminal est posé avec textContent, jamais en HTML.
const fsWorkPanel = ({ native, browse, el, button, diff, drawLines, edited, actions, openMenu }) => {
  const ICONS = {
    changes: 'M9 3H4v18h13v-5M9 3l4 4v3M9 3v4h4M17 8v6M14 11h6M15 17h5',
    files: 'M8 3h7l4 4v10H8zM15 3v4h4M8 7H4v14h11v-4',
    browse: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18',
    actions: 'M4 6h2M9 6h11M4 12h2M9 12h11M4 18h2M9 18h11',
    terminal: 'M3 4h18v16H3zM7 9l3 3-3 3M13 15h4',
    back: 'M19 12H5M11 6l-6 6 6 6',
    forward: 'M5 12h14M13 6l6 6-6 6',
    reload: 'M20 12a8 8 0 1 1-2.5-5.8M20 3v5h-5',
  };
  const NAMES = { changes: 'Changes', files: 'Files', browse: 'Browse', actions: 'Actions' };
  if (/Mac/.test(navigator.platform)) delete NAMES.browse;
  const icon = (name) => {
    const NS = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(NS, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS(NS, 'path');
    path.setAttribute('d', ICONS[name]);
    svg.append(path);
    return svg;
  };
  const iconButton = (name, title, action) => {
    const node = button('', 'fw-icon', action);
    node.title = title;
    node.setAttribute('aria-label', title);
    node.append(icon(name));
    return node;
  };
  const MAC = /Mac/.test(navigator.platform); // Browse n'existe que sous Windows
  const note = (text, problem) => el('small', problem ? 'fw-note fw-problem' : 'fw-note', text);
  const UNREADABLE = 'Aperçu impossible : fichier trop gros ou qui n\'est pas du texte.';

  let tabs = Object.keys(NAMES);
  let current = 'changes';
  let open = false;
  let enabled = false;
  let terminalOpen = false;
  let folder = null;

  // --- Changes ---
  const changesView = el('div', 'fw-view');
  let changed = new Map();
  let turn = 0;
  // Les en-têtes de Git s'arrêtent à la première ligne « @@ » : ensuite, tout est du contenu.
  const patch = (text) => {
    const lines = text.replace(/\n$/, '').split('\n');
    const first = lines.findIndex((l) => l.startsWith('@@'));
    if (first < 0) return null;
    return lines
      .slice(first)
      .map((l) => (/^[+-]/.test(l) ? [l[0], l.slice(1)] : [' ', l.replace(/^ /, '')]));
  };
  const lineOf = (item) => {
    const box = el('details', 'fw-change');
    const head = el('summary');
    const cut = item.path.lastIndexOf('/') + 1;
    head.append(
      el('b', '', item.path.slice(cut)),
      el('span', '', item.path.slice(0, cut)),
      el('i', 'fw-plus', `+${item.added ?? '?'}`),
      el('i', 'fw-minus', `-${item.removed ?? '?'}`),
      el('em', '', item.state),
    );
    head.title = item.path;
    box.append(head);
    let asked = false;
    box.addEventListener('toggle', async () => {
      if (!box.open || asked) return;
      asked = true;
      try {
 const lines = await item.load();
 box.append(lines ? drawLines(lines) : note(UNREADABLE));
      } catch (e) {
        box.append(note(e.message, true));
      }
    });
    return box;
  };
  const showChanges = async () => {
    const mine = ++turn;
    let items;
    let warning = '';
    try {
      items = (await native('changes')).map((item) => ({
 ...item,
        load: async () => {
   const answer = await native('diff', { path: item.path });
   if (typeof answer.diff === 'string') return patch(answer.diff);
   // Sur Mac, le composant donne les deux versions du fichier.
   if ('after' in answer) return answer.binary ? null : diff(answer.before ?? '', answer.after ?? '');
          return typeof answer.new === 'string' ? diff('', answer.new) : null;
        },
      }));
    } catch (e) {
      // Sans Git : seulement ce que l'IA a modifié.
      items = edited();
      warning = `Git indisponible (${e.message}). Seules les modifications de l'IA sont listées.`;
    }
    if (mine !== turn) return;
    changed = new Map(items.map((i) => [i.path, i.state]));
    const opened = new Set(
      [...changesView.querySelectorAll('details[open] > summary')].map((s) => s.title),
    );
    const sum = (key) => items.reduce((total, i) => total + (i[key] ?? 0), 0);
    const head = el('div', 'fw-sum');
    head.append(
      el('b', '', `${items.length} fichier${items.length > 1 ? 's' : ''}`),
      el('i', 'fw-plus', `+${sum('added')}`),
      el('i', 'fw-minus', `-${sum('removed')}`),
      iconButton('reload', 'Actualiser', showChanges),
    );
    const lines = items.map(lineOf);
    changesView.replaceChildren(head);
    if (warning) changesView.append(note(warning));
    if (!lines.length) changesView.append(note('Aucun changement.'));
    changesView.append(...lines);
    for (const line of lines) line.open = opened.has(line.firstChild.title);
  };

  // --- Files ---
  const filesView = el('div', 'fw-view');
  const openFile = async (path) => {
    const head = el('div', 'fw-sum');
    const title = el('b', '', path);
    title.title = path;
    const copy = button('Copier le chemin', 'fw-small', async () => {
      await navigator.clipboard.writeText(path).then(() => (copy.textContent = 'Copié'), () => {});
    });
    const reveal = button(MAC ? 'Finder' : 'Explorateur', 'fw-small', () =>
      native('reveal', { path }).catch((e) => filesView.append(note(e.message, true))),
    );
    reveal.title = `Afficher dans ${MAC ? 'le Finder' : 'l\'Explorateur'}`;
    head.append(iconButton('back', 'Retour aux fichiers', showFiles), title, copy, reveal);
    filesView.replaceChildren(head);
    try {
      const text = await native('read', { path });
      if (typeof text !== 'string') {
        filesView.append(note(UNREADABLE));
        return;
      }
      const lines = text.split(/\r?\n/);
      const code = el('div', 'fw-code');
      code.append(
 el('pre', 'fw-numbers', lines.map((_, i) => i + 1).join('\n')),
        el('pre', '', lines.join('\n')),
      );
      filesView.append(code);
    } catch (e) {
      filesView.append(note(e.message, true));
    }
  };
  const branch = (tree, depth) => {
    const nodes = [];
    const pad = 8 + depth * 14;
    for (const [name, child] of [...tree.folders].sort((a, b) => a[0].localeCompare(b[0]))) {
      const box = el('details', 'fw-folder');
      const head = el('summary', '', name);
      head.style.paddingLeft = `${pad}px`;
      box.append(head);
      // Un gros projet ne se dessine que dossier par dossier.
      box.addEventListener('toggle', () => {
        if (box.open && box.children.length === 1) box.append(...branch(child, depth + 1));
      });
      nodes.push(box);
    }
    for (const path of tree.files) {
      const line = button('', 'fw-file', () => openFile(path));
      line.style.paddingLeft = `${pad + 14}px`;
      line.title = path;
      line.append(el('span', '', path.slice(path.lastIndexOf('/') + 1)));
      if (changed.has(path)) {
        line.dataset.state = changed.get(path);
        line.append(el('em', '', changed.get(path)));
      }
      nodes.push(line);
    }
    return nodes;
  };
  const showFiles = async () => {
    const head = el('div', 'fw-sum');
    head.append(
      el('b', '', folder?.name ?? 'Fichiers'),
      iconButton('reload', 'Actualiser', showFiles),
    );
    try {
      const root = { folders: new Map(), files: [] };
      const paths = await native('files');
      for (const path of paths) {
        let at = root;
 for (const part of path.split('/').slice(0, -1)) {
          if (!at.folders.has(part)) at.folders.set(part, { folders: new Map(), files: [] });
   at = at.folders.get(part);
        }
 at.files.push(path);
      }
      const tree = el('div');
      const filter = el('input', 'fw-filter');
      filter.placeholder = 'Filtrer les fichiers';
      filter.setAttribute('aria-label', filter.placeholder);
      filter.spellcheck = false;
      const draw = () => {
        const wanted = filter.value.trim().toLowerCase();
        if (!wanted) return tree.replaceChildren(...branch(root, 0));
 const found = paths.filter((p) => p.toLowerCase().includes(wanted));
 tree.replaceChildren(...branch({ folders: new Map(), files: found.slice(0, 200) }, 0));
 if (!found.length) tree.append(note('Aucun fichier.'));
        if (found.length > 200) tree.append(note(`${found.length - 200} autres fichiers : précise le filtre.`));
      };
      filter.addEventListener('input', draw);
      draw();
      filesView.replaceChildren(head, filter, tree);
      if (paths.length >= 4000) filesView.append(note('Projet très grand : tous les fichiers ne sont pas affichés.'));
    } catch (e) {
      filesView.replaceChildren(head, note(e.message, true));
    }
  };

  // --- Browse ---
  const browseView = el('div', 'fw-view fw-browse');
  const address = el('input');
  address.placeholder = 'Rechercher ou saisir une adresse';
  address.setAttribute('aria-label', 'Adresse');
  address.spellcheck = false;
  const problem = note('', true);
  problem.hidden = true;
  const page = el('div', 'fw-page');
  page.append(note('Les sites s\'affichent ici, avec un profil séparé de FranceStudent.'));
  const ask = async (op, data) => {
    problem.hidden = true;
    try {
      await browse(op, data);
    } catch (e) {
      problem.textContent = e.message;
      problem.hidden = false;
    }
  };
  const toUrl = (text) => {
    if (/^https?:\/\//i.test(text)) return text;
    if (/^(localhost|127\.0\.0\.1)(:\d+)?(\/|$)/i.test(text)) return `http://${text}`;
    if (/^[^\s/]+\.[a-z]{2,}(:\d+)?([/?#]|$)/i.test(text)) return `https://${text}`;
    return `https://duckduckgo.com/?q=${encodeURIComponent(text)}`;
  };
  address.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || !e.isTrusted || !address.value.trim()) return;
    ask('open', { url: toUrl(address.value.trim()) });
    address.blur();
  });
  const back = iconButton('back', 'Page précédente', () => ask('back'));
  const forward = iconButton('forward', 'Page suivante', () => ask('forward'));
  const reload = iconButton('reload', 'Recharger', () => ask('reload'));
  back.disabled = forward.disabled = reload.disabled = true;
  const bar = el('div', 'fw-address');
  bar.append(back, forward, reload, address);
  browseView.append(bar, problem, page);
  const onBrowse = (state) => {
    if (document.activeElement !== address) address.value = state.url === 'about:blank' ? '' : state.url;
    address.title = state.title;
    back.disabled = !state.back;
    forward.disabled = !state.forward;
    reload.disabled = false;
    reload.dataset.busy = String(state.loading);
  };

  // Le site est une fenêtre Windows posée par-dessus : elle suit ce cadre et passe après les menus.
  let placed = 'hidden';
  let following = false;
  const place = () => {
    following = enabled && open && current === 'browse';
    const r = page.getBoundingClientRect();
    const k = devicePixelRatio;
    const shown = following && r.width > 0 && !document.querySelector('#fw-menu, [role=dialog]');
    const data = { x: r.left * k, y: r.top * k, w: r.width * k, h: r.height * k, shown };
    const now = shown ? JSON.stringify(data) : 'hidden';
    if (now !== placed) {
      placed = now;
      browse('place', data).catch(() => {});
    }
    if (following) requestAnimationFrame(place);
  };
  const follow = () => {
    if (!following) place();
  };

  // --- Terminal ---
  const terminal = el('section');
  terminal.id = 'fw-terminal';
  terminal.setAttribute('aria-label', 'Terminal');
  const screen = el('pre');
  const entry = el('input');
  entry.setAttribute('aria-label', 'Commande');
  entry.placeholder = 'Tape une commande, puis Entrée';
  entry.spellcheck = false;
  entry.autocomplete = 'off';
  const typed = [];
  let at = 0;
  let shown = '';
  const write = (text) => {
    // Couleurs et déplacements du curseur retirés : ce n'est pas un terminal complet.
    const clean = text
      .replace(/\x1b\][^\x07\x1b]*(\x07|\x1b\\)/g, '')
      .replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '')
      .replace(/[\x00-\x08\x0b\x0c\x0e-\x1f]/g, '');
    shown = (shown + clean)
      .replace(/\r+\n/g, '\n')
      .replace(/[^\n\r]*\r(?=[^\n\r])/g, '')
      .slice(-100000);
    const low = screen.scrollHeight - screen.scrollTop - screen.clientHeight < 40;
    screen.textContent = shown;
    if (low) screen.scrollTop = screen.scrollHeight;
  };
  const startTerminal = () => native('term_start').catch((e) => write(`\n${e.message}\n`));
  const restart = async () => {
    await native('term_stop').catch(() => {});
    write('\n');
    if (terminalOpen) startTerminal();
  };
  entry.addEventListener('keydown', async (e) => {
    if (!e.isTrusted || e.isComposing) return;
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      at = Math.max(0, Math.min(typed.length, at + (e.key === 'ArrowUp' ? -1 : 1)));
      entry.value = typed[at] ?? '';
      e.preventDefault();
    } else if (e.key === 'Enter') {
      const text = entry.value;
      entry.value = '';
      if (text.trim() && typed.at(-1) !== text) typed.push(text);
      at = typed.length;
      if (/^\s*cls\s*$/i.test(text)) {
 shown = screen.textContent = '';
 return;
      }
      await startTerminal();
      native('term_write', { text: `${text}\r\n` }).catch((x) => write(`\n${x.message}\n`));
    }
  });
  const setTerminal = (value) => {
    terminalOpen = value;
    refresh();
    if (value) {
      startTerminal();
      entry.focus();
    }
  };
  const closeTerminal = button('×', 'fw-small', () => setTerminal(false));
  closeTerminal.setAttribute('aria-label', 'Masquer le terminal');
  const terminalHead = el('div', 'fw-sum');
  terminalHead.append(
    icon('terminal'),
    el('b', '', 'Terminal'),
    button('Relancer', 'fw-small', restart),
    closeTerminal,
  );
  terminal.append(terminalHead, screen, entry);

  // --- Onglets du panneau et icônes du haut ---
  const side = el('aside');
  side.id = 'fw-panel';
  side.setAttribute('aria-label', 'Panneau du mode Work');
  const strip = el('div', 'fw-strip');
  const views = { changes: changesView, files: filesView, browse: browseView, actions };
  const grip = el('div', 'fw-grip');
  grip.addEventListener('pointerdown', (e) => {
    grip.setPointerCapture(e.pointerId);
    const move = (m) => {
      const width = Math.max(300, Math.min(innerWidth * 0.6, innerWidth - m.clientX - 12));
      document.documentElement.style.setProperty('--fw-wide', `${width}px`);
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener(
      'lostpointercapture',
      () => grip.removeEventListener('pointermove', move),
      { once: true },
    );
  });
  side.append(grip, strip, ...Object.values(views));

  const show = (name) => {
    if (!tabs.includes(name)) tabs.push(name);
    current = name;
    open = true;
    if (name === 'changes') showChanges();
    if (name === 'files' && !filesView.children.length) showFiles();
    refresh();
  };
  const hide = () => {
    open = false;
    refresh();
  };
  const closeTab = (name) => {
    const index = tabs.indexOf(name);
    tabs = tabs.filter((t) => t !== name);
    if (!tabs.length) hide();
    else if (current === name) show(tabs[Math.min(index, tabs.length - 1)]);
    else refresh();
  };
  const add = button('+', 'fw-add-tab', () =>
    openMenu(
      Object.keys(NAMES)
        .filter((n) => !tabs.includes(n))
        .map((n) => ({ label: NAMES[n], run: () => show(n) })),
      add,
    ),
  );
  add.title = 'Rouvrir un onglet';
  add.setAttribute('aria-label', add.title);
  const away = button('⟩', 'fw-hide', hide);
  away.title = 'Ranger le panneau';
  away.setAttribute('aria-label', away.title);

  const tools = el('div');
  tools.id = 'fw-tools';
  const toggles = {};
  for (const name of Object.keys(NAMES).filter((n) => n !== 'actions')) {
    toggles[name] = iconButton(name, NAMES[name], () => (open && current === name ? hide() : show(name)));
  }
  toggles.terminal = iconButton('terminal', 'Terminal', () => setTerminal(!terminalOpen));
  tools.append(...Object.values(toggles));

  const refresh = () => {
    const root = document.documentElement;
    root.toggleAttribute('data-fs-panel', enabled && open);
    root.toggleAttribute('data-fs-terminal', enabled && terminalOpen);
    tools.hidden = !enabled;
    side.hidden = !enabled || !open;
    terminal.hidden = !enabled || !terminalOpen;
    for (const [name, node] of Object.entries(toggles)) {
      const on = name === 'terminal' ? terminalOpen : open && current === name;
      node.setAttribute('aria-pressed', String(on));
    }
    for (const [name, view] of Object.entries(views)) view.hidden = name !== current;
    add.hidden = tabs.length === Object.keys(NAMES).length;
    strip.replaceChildren(
      ...tabs.map((name) => {
        const tab = el('div', 'fw-ptab');
        tab.dataset.on = String(name === current);
        const main = button('', '', () => show(name));
        main.append(icon(name), el('span', '', NAMES[name]));
        const close = button('×', '', () => closeTab(name));
 close.setAttribute('aria-label', `Fermer ${NAMES[name]}`);
        tab.append(main, close);
        return tab;
      }),
      add,
      away,
    );
    follow();
  };

  const STYLE = `
    #fw-tools { position: fixed; top: 5px; right: 200px; z-index: 2147483001; display: flex; gap: 2px;
      color: var(--muted-foreground); pointer-events: auto; }
    :is(#fw-tools, #fw-panel, #fw-terminal)[hidden], :is(#fw-panel, #fw-terminal) [hidden] { display: none !important; }
    .fw-icon { display: grid; flex: none; place-items: center; width: 28px; height: 26px; border-radius: 7px; cursor: pointer; }
    .fw-icon:disabled { opacity: .35; cursor: default; }
    .fw-icon:not(:disabled):hover, .fw-icon[aria-pressed=true] { color: var(--foreground);
      background: color-mix(in srgb, var(--foreground) 12%, transparent); }
    .fw-icon[data-busy=true] { opacity: .5; }
    :is(#fw-tools, #fw-panel, #fw-terminal) svg { flex: none; width: 16px; height: 16px; fill: none;
      stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
    :is(#fw-tools, #fw-panel, #fw-terminal) :is(button, summary, input):focus-visible {
      outline: 2px solid var(--ring); outline-offset: -2px; }

    #fw-panel { position: fixed; top: 44px; right: 12px; bottom: 12px; width: var(--fw-wide, 430px); z-index: 40;
      display: flex; flex-direction: column; overflow: hidden; border-radius: 14px; font-size: 13px;
      color: var(--foreground); background: color-mix(in srgb, var(--popover) 95%, transparent);
      box-shadow: 0 8px 28px rgba(0, 0, 0, .25), inset 0 0 0 1px rgba(128, 128, 128, .22); }
    .fw-grip { position: absolute; inset: 0 auto 0 0; width: 6px; z-index: 1; cursor: ew-resize; touch-action: none; }
    .fw-strip { display: flex; flex: none; height: 36px;
      border-bottom: 1px solid color-mix(in srgb, var(--foreground) 12%, transparent); }
    .fw-ptab { display: flex; flex: 0 1 auto; min-width: 0; color: var(--muted-foreground);
      border-right: 1px solid color-mix(in srgb, var(--foreground) 8%, transparent); }
    .fw-ptab[data-on=true] { color: var(--foreground); box-shadow: inset 0 2px var(--ring);
      background: color-mix(in srgb, var(--foreground) 9%, transparent); }
    .fw-ptab button { display: flex; align-items: center; gap: 6px; min-width: 0; padding: 0 9px; cursor: pointer; }
    .fw-ptab button span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .fw-ptab button:last-child { flex: none; padding: 0 8px 0 0; font-size: 16px; opacity: 0; }
    .fw-ptab:is(:hover, [data-on=true]) button:last-child, .fw-ptab button:last-child:focus-visible { opacity: 1; }
    .fw-add-tab { padding: 0 12px; font-size: 18px; cursor: pointer; }
    .fw-hide { margin-left: auto; padding: 0 12px; cursor: pointer; color: var(--muted-foreground); }
    .fw-view { flex: 1; min-height: 0; padding: 8px; overflow: auto; }
    .fw-note { display: block; padding: 8px; color: var(--muted-foreground); }
    .fw-sum { display: flex; align-items: center; gap: 8px; min-height: 30px; padding: 0 6px; }
    .fw-sum b { flex: 1; min-width: 0; overflow: hidden; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
    .fw-sum i, .fw-change i { flex: none; font: 12px Consolas, monospace; }
    .fw-plus { color: #2aa35a; }
    .fw-minus { color: #e0483a; }
    .fw-change summary, .fw-file, .fw-folder summary { display: flex; align-items: center; gap: 7px; width: 100%;
      padding: 5px 8px; border-radius: 7px; cursor: pointer; text-align: left; list-style: none; }
    .fw-change summary:hover, .fw-file:hover, .fw-folder summary:hover {
      background: color-mix(in srgb, var(--foreground) 8%, transparent); }
    .fw-change b { flex: none; max-width: 60%; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
    .fw-change span { flex: 1; min-width: 0; overflow: hidden; font-size: 11px; color: var(--muted-foreground);
      text-overflow: ellipsis; white-space: nowrap; }
    .fw-change em, .fw-file em { flex: none; width: 14px; font-style: normal; font-weight: 600; text-align: center; color: #c9952b; }
    .fw-folder summary::before { content: '›'; width: 7px; color: var(--muted-foreground); }
    .fw-folder[open] > summary::before { content: '⌄'; }
    .fw-file span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .fw-file[data-state] span { color: #c9952b; }
    #fw-panel .fw-code { display: flex; }
    #fw-panel .fw-code pre { max-height: none; margin: 0; overflow: visible; border-radius: 0; background: none;
      white-space: pre; overflow-wrap: normal; user-select: text; }
    #fw-panel .fw-code .fw-numbers { flex: none; text-align: right; color: var(--muted-foreground); user-select: none; }
    .fw-filter { width: 100%; margin: 2px 0 6px; padding: 5px 10px; border: 0; border-radius: 7px; font-size: 13px;
      color: var(--foreground); background: color-mix(in srgb, var(--foreground) 9%, transparent); }
    .fw-browse { display: flex; flex-direction: column; gap: 6px; overflow: hidden; }
    .fw-address { display: flex; flex: none; gap: 2px; }
    .fw-address input { flex: 1; min-width: 0; margin-left: 4px; padding: 4px 10px; border: 0; border-radius: 7px;
      font-size: 13px; color: var(--foreground); background: color-mix(in srgb, var(--foreground) 9%, transparent); }
    .fw-page { flex: 1; min-height: 0; }

    #fw-terminal { position: fixed; left: 12px; right: 12px; bottom: 12px; height: 240px; z-index: 40; display: flex;
      flex-direction: column; padding: 4px 8px 8px; border-radius: 14px; font-size: 13px; color: var(--foreground);
      background: color-mix(in srgb, var(--popover) 97%, transparent); box-shadow: inset 0 0 0 1px rgba(128, 128, 128, .25); }
    html[data-fs-panel] #fw-terminal { right: calc(var(--fw-wide, 430px) + 22px); }
    html[data-fs-side] #fw-terminal { left: 270px; }
    #fw-terminal pre { flex: 1; min-height: 0; margin: 0; padding: 4px 6px; overflow: auto;
      font: 12px/1.5 Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
    #fw-terminal input { flex: none; padding: 6px 8px; border: 0; border-radius: 7px; font: 12px Consolas, monospace;
      color: var(--foreground); background: color-mix(in srgb, var(--foreground) 8%, transparent); }
    .fw-small { padding: 3px 9px; border-radius: 6px; cursor: pointer; }
    .fw-small:hover { background: color-mix(in srgb, var(--foreground) 10%, transparent); }

    html[data-lg-on] :is(#fw-panel, #fw-terminal) { background: color-mix(in srgb, var(--popover) 60%, transparent);
      backdrop-filter: blur(22px) saturate(1.4); }
    html[data-fs-terminal] .app-shell { height: calc(100vh - 252px) !important; min-height: 0 !important; }
    html[data-fs-terminal] .app-shell main { min-height: 0 !important; max-height: 100% !important; }
    @media (min-width: 900px) { html[data-fs-panel] .app-shell { padding-right: calc(var(--fw-wide, 430px) + 22px); } }
    @media (max-width: 899px) { #fw-panel { left: 12px; width: auto; } html[data-fs-panel] #fw-terminal { display: none; } }`;

  return {
    style: STYLE,
    nodes: [tools, side, terminal],
    show,
    hide,
    onBrowse,
    onTerm: write,
    openTerminal: () => setTerminal(true),
    isOpen: (name) => open && current === name,
    enable: (value) => {
      if (enabled === value) return;
      enabled = value;
      refresh();
    },
    // Un outil de l'IA vient de finir : la liste visible se met à jour.
    update: () => {
      if (enabled && open && current === 'changes') showChanges();
    },
    setProject: (project) => {
      const moved = project?.path !== folder?.path;
      const first = !folder;
      folder = project;
      if (!moved) return;
      changed = new Map();
      filesView.replaceChildren();
      if (!first) restart(); // le terminal suit le nouveau dossier
      if (open && current === 'files') showFiles();
      if (open && current === 'changes') showChanges();
    },
  };
};
