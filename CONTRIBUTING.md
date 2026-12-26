# Comprendre, compiler, publier

## Fonctionnement

| Dossier | Rôle |
|---|---|
| `loader/` | `msimg32.dll`, chargé par l'application au démarrage. Transmet les appels au vrai composant Windows, se branche sur WebView2 et dessine le verre. |
| `glass/` | Partie affichée dans la page, écrite en Rust puis convertie en JavaScript, car la page interdit le WebAssembly. |
| `setup/` | Installateur. |
| `mac/` | Version macOS, avec les mêmes scripts de page que Windows. Compilation : `mac/build.sh`. |
| `work-core/` | Fichiers, Git et annulation du mode Work sur macOS. |
| `apps/` | Applis Linux, Android et iPhone : le site officiel, avec `effort.js` et `quote.js`. |
| `tools/` | Conversion, contrôle de la conversion et signature. |

### Contrôle du PC

L'IA lance `fsplus …` avec `run_command`, un outil de l'application. `loader/src/pc.js` reconnaît cette
commande et la transmet à `loader/src/control/`, qui agit puis capture l'écran. La page envoie la capture
dans les fichiers du compte et la joint au résultat. Aucun port n'est ouvert.

`click "nom"` passe d'abord par UI Automation (`elements.rs`), sans bouger la souris, puis par un vrai
clic si l'élément ne le permet pas. Les clics par position, droits ou doubles utilisent toujours la souris.
La ligne `fsplus quiet` remplace la capture finale par un résumé, sauf en cas d'échec.
Tests : `cargo test --manifest-path loader/Cargo.toml control`. L'essai sur une vraie fenêtre, qui
s'affiche un instant, se lance avec `cargo test --manifest-path loader/Cargo.toml real_window -- --ignored`.

### Mode Work

`loader/src/work.js` observe les outils de l'application, applique les droits de l'agent choisi et affiche
les actions. En Équipe, l'IA change de rôle avec `fswork role …`, traité dans la page et jamais lancé sur le
PC. `loader/src/work.rs` lit le dossier de travail, garde les anciennes versions et lit l'état Git.
`loader/src/panel.js` dessine le panneau et le terminal. `loader/src/browse.rs` ouvre une seconde page
WebView2, avec son propre profil ; l'IA l'utilise avec `fswork browse …`, aussi traité dans la page.
`loader/src/terminal.rs` lance l'invite de commandes de la personne.
Tests : `node --test tools/work.test.mjs`, puis `cargo test --manifest-path loader/Cargo.toml work`.

Journal technique : `%LOCALAPPDATA%\FS Plus\fs-plus.log`.

Pour ouvrir l'application une fois sans l'addon, définir la variable d'environnement `FS_PLUS_OFF=1`.

## Compiler

Il faut Rust (avec la cible `wasm32-unknown-unknown`), `wasm-bindgen-cli` 0.2.100 et Node.js, puis :

```powershell
.\build.ps1
```

L'installateur est créé dans `dist\`.

## Publier une version

1. Augmenter la version dans `loader/Cargo.toml` et `setup/Cargo.toml`. Pour une alpha :
   `0.3.0-alpha.2`, puis `0.3.0-alpha.3`. La version finale est `0.3.0`.
2. Lancer `.\release.ps1`, qui signe la version, écrit l'annonce `updates/fs-plus.txt` et met à
   jour le bouton de téléchargement du README.
3. Créer la version GitHub, avec le tag `v` suivi du numéro et la case *pre-release* pour une
   alpha. Y joindre `FS-Plus-Setup.exe` et `msimg32.dll`, qui sont dans `dist\`.
4. En dernier, envoyer `updates/fs-plus.txt` et `README.md` sur `main` : l'addon propose alors la
   version à tout le monde.

L'addon lit l'annonce à l'adresse de `loader/update-url.txt`, puis télécharge le fichier joint à la
version GitHub. Pour un dérivé, y mettre son propre dépôt. Sans GitHub, placer `msimg32.dll` à côté
de l'annonce et indiquer la page des changements avec `.\release.ps1 -Page https://…`.

## Signature des mises à jour

Chaque version est signée (Ed25519). L'addon refuse un fichier non signé, modifié ou plus ancien.
`Get-FileHash msimg32.dll` doit donner l'empreinte affichée par l'addon.

La clé privée est dans `%USERPROFILE%\.fs-plus\release.key`, hors du dépôt : elle ne doit jamais être
publiée. Perdue, elle oblige chacun à réinstaller l'addon à la main.

Pour publier son propre dérivé, remplacer `loader/release.pub` par sa clé (`sign key`).
