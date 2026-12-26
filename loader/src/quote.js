  // « Demander » sur un passage surligné d'une réponse : le passage est cité dans la zone de saisie.
  // La sélection n'est lue qu'à l'écran. Rien n'est envoyé tant que la personne n'envoie pas.
  (() => {
    const FIELDS = 'textarea,[contenteditable=true]';
    // Ce qui n'est pas une réponse : mes messages, les champs et les menus.
    const OUTSIDE = `.is-user,${FIELDS},nav,[data-sidebar],#fs-effort-panel`;
    let button = null;
    let timer = 0;
    let reported = '';

    const hide = () => {
      button?.remove();
      button = null;
    };

    // Diagnostic dans fs-plus.log : la raison seulement, jamais le texte surligné.
    function report(reason) {
      if (reason === reported) return;
      reported = reason;
      window.chrome.webview.postMessage(`fsplus:report:surligner : ${reason}`);
    }

    const composer = () =>
      [...document.querySelectorAll(FIELDS)].filter((f) => f.getClientRects().length).pop();

    function selected() {
      const selection = getSelection();
      if (!selection || selection.isCollapsed || !selection.rangeCount) return null;
      const range = selection.getRangeAt(0);
      const node = range.commonAncestorContainer;
      const element = node instanceof Element ? node : node.parentElement;
      const text = selection.toString().trim();
      if (!element || !text) return null;
      if (element.closest(OUTSIDE)) return report('hors d’une réponse');
      // Une sélection sur plusieurs messages peut englober l'un des miens.
      if ([...element.querySelectorAll('.is-user')].some((m) => range.intersectsNode(m))) {
        return report('contient un de mes messages');
      }
      return { text, range };
    }

    function quote(text) {
      const field = composer();
      if (!field) return;
      const french = !document.documentElement.lang.startsWith('en');
      const intro = french ? 'À propos de ce passage :' : 'About this passage:';
      const block = `${intro}\n> ${text.replace(/\n/g, '\n> ')}\n\n`;
      field.focus();
      if (field instanceof HTMLTextAreaElement) {
        // Passe par le mutateur natif pour que React voie le changement.
 const { set } = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value');
 set.call(field, block + field.value);
        field.dispatchEvent(new Event('input', { bubbles: true }));
        field.setSelectionRange(field.value.length, field.value.length);
      } else {
        getSelection().collapse(field, 0);
        document.execCommand('insertText', false, block);
 getSelection().selectAllChildren(field);
        getSelection().collapseToEnd();
      }
    }

    function offer() {
      hide();
      const found = selected();
      if (!found) return;
      if (!composer()) return report('zone de saisie introuvable');
      const box = found.range.getBoundingClientRect();
      button = document.createElement('button');
      button.type = 'button';
      button.textContent = document.documentElement.lang.startsWith('en') ? 'Ask' : 'Demander';
      const left = Math.min(Math.max(box.left + box.width / 2 - 50, 8), innerWidth - 108);
      // Au-dessus du passage, ou en dessous s'il touche le haut de la fenêtre.
      const top = box.top > 52 ? box.top - 44 : Math.min(box.bottom + 8, innerHeight - 44);
      button.style.cssText =
        `position:fixed;left:${left}px;top:${top}px;width:100px;height:36px;z-index:2147483647;` +
        'border-radius:18px;border:1px solid GrayText;background:Canvas;color:CanvasText;' +
 'box-shadow:0 4px 16px rgba(0,0,0,.25);cursor:pointer;pointer-events:auto';
      // Garde la sélection pendant le clic.
      button.addEventListener('pointerdown', (e) => e.preventDefault());
      button.addEventListener('click', (e) => {
        if (!e.isTrusted) return;
        quote(found.text);
        hide();
      });
      document.body.append(button);
      report('bouton affiché');
    }

    // Suit la sélection elle-même : l'application peut retenir les événements de la souris.
    document.addEventListener('selectionchange', () => {
      clearTimeout(timer);
      if (getSelection()?.isCollapsed) hide();
      else timer = setTimeout(offer, 250);
    });
    document.addEventListener('scroll', hide, true);
    addEventListener('resize', hide);
  })();
