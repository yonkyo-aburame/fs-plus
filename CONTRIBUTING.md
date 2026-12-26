# Comprendre, compiler, publier

## Fonctionnement

| Dossier | Rôle |
|---|---|
| `loader/` | `msimg32.dll`, chargé par l'application au démarrage. Transmet les appels au vrai composant Windows, se branche sur WebView2 et dessine le verre. |
| `glass/` | Partie affichée dans la page, écrite en Rust puis convertie en JavaScript, car la page interdit le WebAssembly. |
| `work-core/` | Socle du mode Work, partagé Windows/macOS : dossier de travail, fichiers, Git, sauvegardes/annulation, commandes et arrêt. |
| `setup/` | Installateur. |
| `mac/` | Version macOS : `fsplus.dylib`, chargé par `DYLD_INSERT_LIBRARIES` dans une copie re-signée de l'application, lanceur et application `FS Plus.app`. |
| `tools/` | Conversion, contrôle de la conversion et signature. |

### Contrôle du PC

L'IA lance `fsplus …` avec `run_command`, un outil de l'application. `loader/src/pc.js` reconnaît cette
commande et la transmet à `loader/src/control/`, qui agit puis capture l'écran. La page envoie la capture
dans les fichiers du compte et la joint au résultat. Aucun port n'est ouvert.

Sous Windows, `click "nom"` passe d'abord par UI Automation (`elements.rs`), sans bouger la souris, puis
par un vrai clic si l'élément ne le permet pas. Les clics par position, droits ou doubles utilisent toujours
la souris. La ligne `fsplus quiet` remplace la capture finale par un résumé, sauf en cas d'échec.
Tests : `cargo test --manifest-path loader/Cargo.toml control`. L'essai sur une vraie fenêtre, qui
s'affiche un instant, se lance avec `cargo test --manifest-path loader/Cargo.toml real_window -- --ignored`.

### Effort et Demander

`loader/src/effort.js` (sélecteur d'effort) et `loader/src/quote.js` (bouton Demander) sont assemblés dans
`page.js` par les deux `build.rs`, chacun isolé par un `try/catch`.

### Mode Work (ultra expérimental)

Le mode Work est ultra expérimental : son interface est récente et peut encore casser. Le reste de
FS Plus ne dépend pas de lui (chaque partie du script de la page est isolée par un `try/catch`).

Le mode Work vit dans la page (`loader/src/work/` : `logic.js` pour les règles, `ui.js` pour les briques
d'affichage, `app.js` pour l'interface, `work.css` pour les styles). `loader/build.rs` et `mac/build.rs`
assemblent ces fichiers dans `loader/src/page.js`, à la place de `/*WORK*/`.

La page parle au natif par `window.chrome.webview` :

- `fsplus:work:<json>` (demandes `project`, `files`, `read`, `changes`, `diff`, `before`, `after`,
  `undo`, `reveal`, `run`, `kill`) ; réponses `{id, ok, value|error}`, flux des commandes
  `{run, data}` puis `{run, done, code, duration_ms, killed}`. Côté Windows : `loader/src/work.rs` et
  `loader/src/browse.rs` ; côté macOS : `mac/src/work.rs` (sans navigateur intégré). Toute la logique
  commune est dans `work-core/`.
- `fsplus:browse:<json>` (Windows seulement) : `loader/src/browse.rs` pilote une seconde WebView2 avec
  un dossier de données séparé (`FS Plus/browse`).

Intégration : la barre `#fsw-topbar` se pose dans l'en-tête vide de 40 px en haut de la colonne de
contenu (`main`), avec les mêmes bords mesurés par `--fsw-left`, `--fsw-top-offset` et `--fsw-right`.
Elle n'a ni fond ni liseré propre et laisse passer la souris hors de ses contrôles. Le panneau
`#fsw-dock` reprend le fond, le bord et le rayon de la barre latérale native et réserve sa largeur
par `padding-right` sur `main`. La zone de saisie de l'application n'est jamais modifiée.

L'effet hiver est un petit jeu décoratif indépendant du mode Work (section « Effet hiver » dans
`loader/src/work/app.js` et styles `fsw-winter*` dans `work.css`) : neige plein écran dessinée dans
un `<canvas>` fixe, congère SVG arrondie posée sur le bord du champ de saisie d'une nouvelle
conversation, quatre bonshommes et une boule libre. Un clic sur un bonhomme le fait s'effondrer en
morceaux et laisse un monticule sur la congère (celui à l'écharpe rouge garde des bouts de laine).
La boule libre s'attrape à la souris : on la lève, on la déplace, on la lâche (elle retombe et
s'écrase en monticule) ou on la fait rouler sur la congère, où elle creuse un sillon, ramollit les
monticules sur son passage et grossit en renversant les bonhommes qu'elle percute. Un clic sur la
congère fait apparaître une nouvelle petite boule. La congère est redessinée par le script (tas et
sillons) et la scène se reconstruit toute seule quand les quatre bonshommes sont tombés.

Intégration : le calque `.fsw-winter` est fixe, sous la barre (`#fsw-topbar`, z-index 30) et le
panneau (`#fsw-dock`, 25), et laisse passer la souris partout (seuls les bonhommes, la boule libre
et la congère la prennent). La scène est placée et mise à l'échelle sur le vrai panneau du champ de saisie
(mesuré dans `.app-composer-bar`), puis recalculée à chaque redimensionnement et par le suivi
périodique (`applyHome`). Elle n'est visible que sur l'accueil (`isHome()` : `/` ou `/new`) et quand
`state.winter` est actif ; sinon `winterClear()` vide les timers, les boules et les tas et
`winterStop()` arrête le canvas. Le flocon de la barre bascule l'effet (`fsp-work:winter`). En
`prefers-reduced-motion`, les flocons et les animations CSS sont coupés. L'accueil d'origine (logo,
message, saisie) n'est pas modifié et la scène ne bloque ni le champ, ni les icônes, ni la barre,
ni le panneau.

Les modifications de l'IA sont enregistrées avant/après (`work-core/src/snap.rs`) pour pouvoir être
annulées seulement si le fichier n'a pas changé depuis. Tests : `cargo test --manifest-path work-core/Cargo.toml`, `cargo test --manifest-path loader/Cargo.toml`,
`node --test tools/work.test.mjs`.

Journal technique : `%LOCALAPPDATA%\FS Plus\fs-plus.log`.

Pour ouvrir l'application une fois sans l'addon, définir la variable d'environnement `FS_PLUS_OFF=1`.

## Compiler

Il faut Rust (avec la cible `wasm32-unknown-unknown`), `wasm-bindgen-cli` 0.2.100 et Node.js, puis :

```powershell
.\build.ps1
```

L'installateur est créé dans `dist\`.

## Compiler sur macOS

Sur un Mac, avec Rust (cibles `wasm32-unknown-unknown`, `aarch64-apple-darwin`,
`x86_64-apple-darwin`), `wasm-bindgen-cli` 0.2.100, Node.js et les outils Xcode :

```sh
chmod +x mac/build.sh
mac/build.sh
```

`dist/fsplus.dylib` (addon universel signé ad-hoc) et `dist/mac/FS-Plus-macOS.dmg` sont créés.
Le workflow `.github/workflows/mac.yml` fait de même sur GitHub (macos-15).

FS Plus.app copie FranceStudent IA dans `~/Library/Application Support/FS Plus/App/`, y installe le
lanceur (`francestudent-gpt`, le vrai binaire devient `francestudent-gpt.real`), re-signe la copie
ad-hoc sans protection renforcée puis l'ouvre. L'addon est dans
`~/Library/Application Support/FS Plus/fsplus.dylib`, le journal dans `fs-plus.log` au même endroit.

Sur macOS :

- `mac/src/live.rs` capture les fenêtres situées derrière celle de l'application
  (`CGWindowListCreateImage`, autorisation *Enregistrement de l'écran*) et envoie des images JPEG à la
  page ; elle les affiche dans `#lg-live` derrière son contenu, et les `backdrop-filter` existants
  les réfractent en direct. Sans autorisation, le verre utilise la photo du fond d'écran.
- `mac/src/control/` porte le contrôle du PC : commandes `fsplus` de `commands.rs` (mêmes actions
  que Windows), `CGEvent` pour la souris et le clavier, l'API Accessibilité (`AX*`) pour lire les
  éléments et le texte, `osascript` pour les accords, un *event tap* pour l'arrêt par Échap deux fois.
  Les autorisations se règlent dans **Réglages Système > Confidentialité et sécurité**.

## Publier une version

1. Augmenter la version dans `loader/Cargo.toml`, `setup/Cargo.toml` et `mac/Cargo.toml`. Pour une
   alpha : `0.3.0-alpha.2`, puis `0.3.0-alpha.3`. La version finale est `0.3.0`.
2. Placer `fsplus.dylib` (et la version macOS) dans `dist\`, puis lancer `.\release.ps1` : il signe
   la version Windows (`updates/fs-plus.txt`), la version macOS (`updates/fs-plus-mac.txt`) si
   `dist\fsplus.dylib` est présent, et met à jour le bouton de téléchargement du README.
3. Créer la version GitHub, avec le tag `v` suivi du numéro et la case *pre-release* pour une
   alpha. Y joindre `FS-Plus-Setup.exe`, `msimg32.dll`, `fsplus.dylib` et `FS-Plus-macOS.dmg`.
4. En dernier, envoyer `updates/` et `README.md` sur `main` : l'addon propose alors la version à
   tout le monde.

L'addon lit l'annonce à l'adresse de `loader/update-url.txt`, puis télécharge le fichier joint à la
version GitHub. Pour un dérivé, y mettre son propre dépôt. Sans GitHub, placer `msimg32.dll` à côté
de l'annonce et indiquer la page des changements avec `.\release.ps1 -Page https://…`.

## Signature des mises à jour

Chaque version est signée (Ed25519). L'addon refuse un fichier non signé, modifié ou plus ancien.
`Get-FileHash msimg32.dll` (ou `shasum -a 256 fsplus.dylib` sur Mac) doit donner l'empreinte
affichée par l'addon. Windows signe le domaine `fs-plus` (`sign file`), macOS le domaine
`fs-plus-mac` (`sign mac`).

La clé privée est dans `%USERPROFILE%\.fs-plus\release.key`, hors du dépôt : elle ne doit jamais être
publiée. Perdue, elle oblige chacun à réinstaller l'addon à la main.

Pour publier son propre dérivé, remplacer `loader/release.pub` par sa clé (`sign key`).
