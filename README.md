<p align="center">
  <img src="docs/banner.svg" alt="FS Plus, un addon pour FranceStudent IA" width="100%">
</p>

<p align="center">
  <b><a href="../../releases/download/v0.3.0-alpha.15/FS-Plus-Setup.exe">⬇️ Télécharger l'alpha pour Windows</a></b>
  &nbsp;·&nbsp; <b><a href="../../releases/download/v0.3.0-alpha.15/FS-Plus-macOS.dmg">🍎 Télécharger l'alpha pour macOS</a></b>
  &nbsp;·&nbsp; <a href="../../releases">Nouveautés</a>
  &nbsp;·&nbsp; <a href="../../issues/new/choose">Signaler un problème</a>
</p>

**FS Plus** ajoute des fonctions à l'application **FranceStudent IA** déjà installée sur ton PC
(Windows et macOS). Il ne modifie pas le fichier de l'application, ne contient pas son code et se
retire quand tu veux.

> [!WARNING]
> **Version alpha.** Des bugs sont possibles et tout peut encore changer. Projet indépendant, testé
> avec FranceStudent IA 0.3.2 sur Windows 11 ; la version macOS est une alpha.

## Ce qu'il ajoute

| | |
|---|---|
| 🫧 **Liquid Glass** | L'interface devient du verre et déforme en direct ce qui se trouve derrière. Six styles (Regular, Frosted, Dome, Clair, Océan, Discret), 11 réglages et une apparence automatique (suivre Windows ou la nuit). Sur Mac, le verre en direct réfracte aussi ce qui se trouve derrière la fenêtre ; sans l'autorisation d'enregistrement de l'écran, il utilise une photo du fond d'écran. |
| 🖱️ **Contrôle du PC** | Demande à l'IA d'agir sur ton PC : elle voit l'écran, bouge la souris et tape au clavier. Elle peut cliquer par nom, attendre un élément, lire le texte d'une fenêtre ou ne voir qu'une seule fenêtre. Un bandeau avec **Arrêter** suit le travail, la vitesse des gestes se règle (Windows), et une option demande ton accord avant chaque clic. Désactivé par défaut. Sur Mac, autorise FS Plus dans **Réglages Système > Confidentialité et sécurité** (Accessibilité et Enregistrement de l'écran). |
| 🧠 **Effort de raisonnement** | Dans la zone de saisie, une pastille remplace le sélecteur de modèle : un curseur à six crans (Aucun à Très élevé), avec le choix du modèle juste à côté. |
| 💬 **Demander** | Surligne un passage d'une réponse, puis clique sur **Demander** : il est cité dans la zone de saisie. Rien n'est envoyé avant que tu l'envoies. |
| 🧪 **Mode Work (ultra expérimental)** | Un espace de travail intégré à l'application : agents (Plan, Build, Équipe, Codeur, Reviewer, Testeur), fichiers modifiés, fichiers du projet, actions de l'IA avec annulation, terminal et sessions. La barre supérieure et le panneau de droite prennent leur place sans rien recouvrir. Détails ci-dessous. |
| ❄️ **Effet hiver** | Sur une nouvelle conversation, la neige tombe sur toute la fenêtre et une congère arrondie avec quatre bonshommes de neige se pose sur le bord du champ de saisie. C'est un petit bac à neige : cliquer un bonhomme le fait s'effondrer en morceaux et laisse un monticule ; on attrape la boule libre à la souris, on la lève, on la lâche (elle retombe et s'écrase) ou on la fait rouler sur la congère, où elle creuse un sillon, ramollit les monticules et grossit en renversant les bonhommes qu'elle percute. Cliquer la congère fait apparaître une nouvelle petite boule. Quand les quatre bonshommes sont tombés, la scène se reconstruit toute seule après un instant. Le calque laisse passer la souris partout ailleurs : l'accueil classique (logo, message, champ) et le reste de l'interface ne changent pas. Le flocon dans la barre du haut active ou coupe l'effet (gardé en mémoire). |
| 🔗 **Styles à partager** | Ton réglage et ton thème tiennent dans un code : envoie-le, l'autre le colle. |
| 📌 **Premier plan** | Une épingle garde l'application au-dessus des autres fenêtres. |
| ⌨️ **Raccourci global** | `Ctrl+Alt+F` (`Ctrl+Option+F` sur Mac) montre ou cache l'application depuis n'importe où (à activer dans les réglages). |
| 🔔 **Mises à jour au choix** | FS Plus te prévient, tu décides. Rien n'est téléchargé sans ton accord. Les nouveautés s'affichent dans l'app, et tu peux ne recevoir que les versions finales. |

## Installer

1. Installe d'abord **FranceStudent IA**. Si tu as encore **FranceStudent GPT**, son ancien nom, mets-la à jour.
2. Télécharge [**FS-Plus-Setup.exe**](../../releases/download/v0.3.0-alpha.15/FS-Plus-Setup.exe) et lance-le.
3. Ferme l'application, puis rouvre-la.

Les réglages sont dans **Paramètres > Apparence**.

**Désinstaller ou réinstaller :** relance `FS-Plus-Setup.exe`.

### Sur macOS (alpha)

1. Installe d'abord **FranceStudent IA**, puis ferme-la.
2. Télécharge [**FS-Plus-macOS.dmg**](../../releases/download/v0.3.0-alpha.15/FS-Plus-macOS.dmg), ouvre-le et glisse **FS Plus** dans Applications.
3. Au premier lancement, fais un clic droit sur **FS Plus** puis **Ouvrir** (l'application n'est pas notariée). Si macOS refuse : **Réglages Système > Confidentialité et sécurité > Ouvrir quand même**.
4. Ouvre ensuite **FS Plus** : il lance une copie de FranceStudent IA avec l'addon, sans modifier l'application installée.

Sur Mac, FS Plus ajoute Liquid Glass (avec le verre en direct), le contrôle du PC, le mode Work (sans
l'onglet Browse), le premier plan, le suivi des générations, le raccourci `Ctrl+Option+F` et les mises à
jour au choix.

Pour le verre en direct et le contrôle du PC, macOS demande des autorisations, à accorder une fois
dans **Réglages Système > Confidentialité et sécurité** : **Enregistrement de l'écran** (captures,
verre en direct) et **Accessibilité** (souris, clavier, Échap deux fois). L'anneau bleu autour de la
souris n'existe pas sur Mac : le bandeau **Arrêter** s'affiche en haut de la fenêtre. Pour désinstaller :
supprime **FS Plus** et le dossier `~/Library/Application Support/FS Plus`.

## Régler l'effort

Clique sur la pastille du modèle, dans la zone de saisie, et déplace le curseur. Le bouton ↺ revient à **Moyen**.

- **Modèles Claude :** l'effort est **simulé**. Une consigne est ajoutée à la fin de ton message, visible
  dans la conversation (**Moyen** n'ajoute rien). Le choix reste sur ton PC.
- **Autres modèles :** la pastille modifie le réglage d'effort GPT de ton compte France Student.

## Laisser l'IA contrôler le PC

FS Plus suffit, il n'y a rien d'autre à installer.

1. Dans **Paramètres > Ordinateur**, active les outils, choisis un dossier de travail et ne désactive
   pas les commandes.
2. Dans **Paramètres > Contrôle du PC**, allume l'interrupteur et accepte.
3. Ouvre une nouvelle conversation avec un modèle **Claude ou GPT**, puis demande par exemple
   « Ouvre Paint et dessine une maison ».

Un anneau bleu fin suit la souris et une pilule sombre « L'IA contrôle ton PC » (rappelant qu'Échap deux fois arrête tout) s'affiche en haut de l'écran pendant que l'IA travaille.
Sous Windows, le bouton **Arrêter**, ou **Échap deux fois de suite**, interrompt la tâche en cours : le contrôle
reste activé et l'IA peut de nouveau agir après ton prochain message. Pour le désactiver, coupe l'interrupteur.
Sur Mac, les deux coupent tout de suite le contrôle.

Sous Windows, la **vitesse des gestes** (Lente, Normale, Rapide) se choisit dans **Paramètres > Contrôle du PC**.

Dans **Paramètres > Contrôle du PC**, l'option « Demander avant chaque clic et chaque frappe » fait valider chaque action par l'IA dans une fenêtre du système. Sans elle, l'IA agit sans demander d'accord à chaque étape, même si l'application demande d'habitude de valider les commandes. Elle peut se tromper ou se laisser influencer par un texte affiché à l'écran.
> Reste devant ton PC et ferme ce qui est privé : elle voit tout l'écran.

- Les captures sont envoyées à France Student et au fournisseur du modèle. Elles sont enregistrées dans
  tes fichiers France Student, avec un effacement prévu après un jour.
- Chaque commande compte comme un message dans ta limite du jour, et une réponse en contient 25 au plus.
- FS Plus refuse d'écrire ou de cliquer dans les terminaux, la fenêtre Exécuter et l'éditeur du registre.

## Le mode Work (ultra expérimental)

> [!WARNING]
> Le mode Work est **ultra expérimental**. Son interface vient d'être refaite et n'a pas encore été
> beaucoup utilisée : des bugs d'affichage ou de comportement sont possibles, et les fonctions
> peuvent changer ou disparaître. Garde une copie de ton travail avant de laisser l'IA modifier des
> fichiers. Le reste de FS Plus (verre, contrôle du PC, etc.) fonctionne sans lui.

Le sélecteur **Chat | Work** en haut de l'application (une pastille arrondie façon OpenAI) ouvre un espace de travail intégré. Sur une nouvelle conversation, la zone de saisie est placée au milieu de l'écran, sous le message d'accueil, sans rien retirer à ses fonctions (pièces jointes, modèle, dictée). La barre est posée dans l'en-tête de l'application, sans bande ni fond séparé, et le panneau de droite reprend le style de la barre latérale. Tous deux réservent leur place : ils ne recouvrent ni le texte ni les boutons de l'application.

- **Agents** : **Plan** lit seulement, **Build** peut tout faire, **Équipe** lance un orchestrateur qui
distribue le travail (`fswork role codeur`, `testeur` ou `reviewer`), **Codeur** modifie les fichiers,
**Reviewer** lit, **Testeur** lance les commandes. L'IA reste dans le dossier de travail choisi dans
**Paramètres > Ordinateur**.
- **Changes** : les fichiers modifiés du projet (avec Git : ajouts et retraits, diff coloré ; sinon
  les modifications faites par l'IA).
- **Files** : l'arborescence du projet, un filtre, l'aperçu d'un fichier avec ses numéros de ligne,
  le bouton **Afficher dans l'explorateur** et **Copier le chemin**.
- **Actions** : chaque outil utilisé par l'IA, avec son résultat et le bouton **Annuler** pour remettre
  le fichier dans son état d'avant. L'annulation est refusée si le fichier a changé depuis.
- **Terminal** : un lanceur de commandes dans le dossier du projet, avec **Stop**, le code de sortie et
  la durée. L'IA n'écrit jamais dans ce terminal.
- **Browse** (Windows seulement) : un navigateur intégré que l'IA peut lire, cliquer et remplir.
- **Sessions** : des onglets pour passer d'une conversation Work à l'autre sans les fermer.

**Stop** refuse les actions suivantes de l'IA jusqu'à ton prochain message. Tape `/` dans la zone de
saisie pour voir les commandes, `@` pour citer un fichier, `Alt+W` pour passer de Chat à Work.

Limites de l'alpha : sur Mac, l'onglet **Browse** n'existe pas encore ; le **Terminal** lance des
commandes, ce n'est pas un terminal interactif (pas de programme qui attend une saisie) ; le mode
Work ne s'applique qu'aux nouveaux messages et qu'aux conversations où les outils de l'ordinateur
sont activés.

## Questions fréquentes

<details>
<summary><b>Windows ou mon antivirus affiche une alerte, est-ce normal ?</b></summary><br>

C'est possible : l'installateur n'a pas de certificat payant, et la façon dont l'addon se branche sur
l'application peut être signalée par un antivirus. Ne contourne pas l'alerte les yeux fermés. Compare
d'abord l'empreinte de ton fichier à celle de la page de la version :

```powershell
Get-FileHash .\FS-Plus-Setup.exe
```

Tu peux aussi lire le code et [compiler l'addon toi-même](CONTRIBUTING.md).
</details>

<details>
<summary><b>FS Plus n'apparaît pas, ou l'application demande une mise à jour à chaque ouverture</b></summary><br>

Tu ouvres sans doute l'ancienne application, **FranceStudent GPT**. Ouvre **FranceStudent IA** depuis le
menu Démarrer, ou relance `FS-Plus-Setup.exe` : il propose de corriger l'ancien raccourci.
</details>

<details>
<summary><b>FS Plus voit-il mes conversations ?</b></summary><br>

L'addon s'exécute dans la page de l'application, mais il n'enregistre pas tes conversations et ne les
envoie nulle part ailleurs. Pour le sélecteur d'effort, il garde en mémoire les en-têtes d'accès de
l'application afin de lire la liste des modèles et de lire ou modifier ton réglage d'effort, uniquement
auprès de France Student. Avec Claude, il ajoute la consigne d'effort à ton message. Quand le contrôle du PC est allumé, il ajoute une courte consigne à ton
premier message, joint les captures à la conversation et utilise pour cela la session de l'application,
seulement avec France Student. Le code est public pour que chacun puisse le vérifier.
</details>

<details>
<summary><b>Que fait-il sur Internet ?</b></summary><br>

Il lit la liste des modèles et ton réglage d'effort auprès de France Student, et l'enregistre quand tu le
changes. Il cherche aussi si une nouvelle version existe, sur GitHub. Cette recherche se coupe dans
**Paramètres > Apparence > FS Plus**. Si le contrôle du PC est allumé, il envoie aussi les captures
demandées par l'IA à France Student.
</details>

<details>
<summary><b>Pourquoi capture-t-il les fenêtres derrière l'application ?</b></summary><br>

Pour dessiner l'effet de verre. Il capture jusqu'à 4 fenêtres. Les images restent sur ta carte
graphique, elles ne sont ni enregistrées ni envoyées. Si tu coupes Liquid Glass, la capture s'arrête.
</details>

<details>
<summary><b>L'application ne s'ouvre plus correctement, que faire ?</b></summary><br>

Après trois démarrages ratés, FS Plus se désactive tout seul. Tu peux aussi le désinstaller avec
`FS-Plus-Setup.exe`, puis [signaler le problème](../../issues/new/choose).
</details>

## Participer

Une idée ou un bug ? [Ouvre un ticket](../../issues/new/choose). Pour le code, tout est dans
[CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). Les formules de réfraction viennent de
[LiquidGlass](https://github.com/ybouane/liquidglass) de ybouane (MIT).
FranceStudent IA appartient à France Student et n'est pas inclus dans ce dépôt.
