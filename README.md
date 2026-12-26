<p align="center">
  <img src="docs/banner.svg" alt="FS Plus, un addon pour FranceStudent IA" width="100%">
</p>

<p align="center">
  <b><a href="https://github.com/extraopaa/fs-plus/releases/download/v0.3.0-alpha.5/FS-Plus-Setup.exe">⬇️ Version officielle de FS Plus</a></b>
  &nbsp;·&nbsp; <a href="../../releases">Nouveautés</a>
  &nbsp;·&nbsp; <a href="../../issues/new/choose">Signaler un problème</a>
</p>

**FS Plus** ajoute des fonctions à l'application Windows **FranceStudent IA** déjà installée sur ton
PC. Il ne modifie pas le fichier de l'application, ne contient pas son code et se retire quand tu veux.

> [!WARNING]
> **Version alpha.** Des bugs sont possibles et tout peut encore changer. Projet indépendant, testé
> avec FranceStudent IA 0.3.2 sur Windows 11.

> [!IMPORTANT]
> **Ce dépôt est un fork, en pré-alpha.** FS Plus est créé par [extraopaa](https://github.com/extraopaa/fs-plus),
> avec la version Mac et le suivi des réponses. [Tiplot](https://github.com/Tiplot/fs-plus) apporte l'effort,
> **Demander** et les améliorations du contrôle du PC. [yonkyo-aburame](https://github.com/yonkyo-aburame/fs-plus)
> apporte ce mode Work et les applis Linux, Android et iPhone.

## Selon ton appareil

| | Ce que tu as | État |
|---|---|---|
| **Windows** | Tout | Compilé, à tester en entier |
| **macOS** | Tout, sauf Browse et la vitesse des gestes | Jamais essayé sur un vrai Mac avec ce Work |
| **Linux** | Le site officiel, avec l'effort et **Demander** | Jamais essayé par une personne |
| **Android** (APK) | Le site officiel, avec l'effort et **Demander** | Jamais essayé sur un téléphone |
| **iPhone** (IPA) | Le site officiel, avec l'effort et **Demander** | Jamais essayé sur un iPhone |

Les applis Linux, Android et iPhone ne sont **pas des applis officielles** de France Student. Elles ouvrent
`ia.francestudent.org` et n'ont ni Work, ni terminal, ni contrôle de l'appareil. L'IPA n'est pas signée : il
faut la signer avec son propre compte Apple, par exemple avec AltStore ou SideStore, et la renouveler tous les
7 jours avec un compte gratuit. L'APK a une clé d'essai : désinstalle l'ancienne avant d'en mettre une autre.

## Ce qu'il ajoute

| | |
|---|---|
| 🫧 **Liquid Glass** | L'interface devient du verre et déforme en direct ce qui se trouve derrière. Six styles (Regular, Frosted, Dome, Clair, Océan, Discret), 11 réglages et une apparence automatique (suivre Windows ou la nuit). |
| 🖱️ **Contrôle du PC** | Demande à l'IA d'agir sur ton PC : elle voit l'écran, bouge la souris et tape au clavier. Elle peut cliquer par nom, attendre un élément, lire le texte d'une fenêtre ou ne voir qu'une seule fenêtre. Un bandeau avec **Arrêter** suit le travail, la vitesse des gestes se règle, et une option demande ton accord avant chaque clic. Désactivé par défaut. |
| 🧠 **Effort de raisonnement** | Dans la zone de saisie, une pastille remplace le sélecteur de modèle : un curseur à six crans (Aucun à Très élevé), avec le choix du modèle juste à côté. |
| 💬 **Demander** | Surligne un passage d'une réponse, puis clique sur **Demander** : il est cité dans la zone de saisie. Rien n'est envoyé avant que tu l'envoies. |
| 🛠️ **Work** *(alpha, pas fini)* | Un espace pour travailler sur un projet avec l'IA : agents, fichiers, changements, navigateur et terminal. [Voir le détail](#mode-work-alpha). |
| 🔗 **Styles à partager** | Ton réglage et ton thème tiennent dans un code : envoie-le, l'autre le colle. |
| 📌 **Premier plan** | Une épingle garde l'application au-dessus des autres fenêtres. |
| ⌨️ **Raccourci global** | `Ctrl+Alt+F` montre ou cache l'application depuis n'importe où (à activer dans les réglages). |
| 🔔 **Mises à jour au choix** | FS Plus te prévient, tu décides. Rien n'est téléchargé sans ton accord. Les nouveautés s'affichent dans l'app, et tu peux ne recevoir que les versions finales. |

## Installer

1. Installe d'abord **FranceStudent IA**. Si tu as encore **FranceStudent GPT**, son ancien nom, mets-la à jour.
2. Télécharge [**FS-Plus-Setup.exe**](https://github.com/extraopaa/fs-plus/releases/download/v0.3.0-alpha.5/FS-Plus-Setup.exe) et lance-le.
3. Ferme l'application, puis rouvre-la.

Les réglages sont dans **Paramètres > Apparence**.

**Désinstaller ou réinstaller :** relance `FS-Plus-Setup.exe`.

## Régler l'effort

Clique sur la pastille du modèle, dans la zone de saisie, et déplace le curseur. Le bouton ↺ revient à **Moyen**.

- **Modèles Claude :** l'effort est **simulé**. Une consigne est ajoutée à la fin de ton message, visible dans la conversation (**Moyen** n'ajoute rien). Le choix reste sur ton PC.
- **Autres modèles :** la pastille modifie le réglage d'effort GPT de ton compte France Student.

## Mode Work (alpha)

Les fichiers sont dans les [versions de ce fork](https://github.com/yonkyo-aburame/fs-plus/releases), à installer à la main. Une mise à jour officielle de FS Plus remplace ce Work par celui de l'auteur.

> [!WARNING]
> **Pas fini.** Des parties peuvent ne pas marcher. Travaille sur un projet sauvegardé, et relis ce que l'IA change.

Choisis **Work** en haut de la fenêtre, puis ton dossier de projet. C'est toujours toi qui envoies les messages.

Mode apporté par [yonkyo-aburame](https://github.com/yonkyo-aburame/fs-plus).

### Ce que Work ajoute

| | |
|---|---|
| 📝 **Changes** | Les fichiers modifiés depuis le dernier commit, avec les lignes ajoutées et retirées. Un clic montre le détail. Sans Git, seules les modifications de l'IA sont listées. |
| 📁 **Files** | L'arborescence du projet, un filtre, la lecture des fichiers et **Afficher dans l'Explorateur**. |
| 🌐 **Browse** | Un navigateur intégré, avec un profil séparé de FranceStudent. Les agents Build et Testeur peuvent y ouvrir une page, la lire, cliquer et écrire, sauf dans les mots de passe. |
| ⌨️ **Terminal** | Une invite de commandes sous le chat, dans le dossier du projet. Elle est à toi : l'IA n'y écrit pas. |
| 🤖 **Agents** | Plan, Build, Équipe, Codeur, Reviewer et Testeur. Les outils interdits à un agent sont bloqués. |
| ↶ **Actions** | Tout ce que l'IA a fait, avec **Annuler** pour ses modifications de fichiers et **Stop** pour l'arrêter. |
| 💬 **Saisie** | Les commandes `/`, les fichiers avec `@`, le choix du dossier et des onglets de conversation. |

### Où ça en est

- **Essayé dans l'application :** créer puis modifier un fichier avec Build, et ouvrir une page dans Browse.
- **Pas encore confirmé dans l'application :** le reste de Browse, Changes, Files, Terminal, Équipe, Annuler, Stop, les
  onglets et le choix du dossier.
- **Limites connues :**
  - Files ne permet pas encore de modifier un fichier.
  - Le terminal n'affiche ni les couleurs ni les programmes plein écran, et `Ctrl+C` n'y marche pas :
    **Relancer** arrête la commande.
  - En Équipe, une seule IA prend les rôles l'un après l'autre.

## Laisser l'IA contrôler le PC

FS Plus suffit, il n'y a rien d'autre à installer.

1. Dans **Paramètres > Ordinateur**, active les outils, choisis un dossier de travail et ne désactive
   pas les commandes.
2. Dans **Paramètres > Contrôle du PC**, allume l'interrupteur et accepte.
3. Ouvre une nouvelle conversation avec un modèle **Claude ou GPT**, puis demande par exemple
   « Ouvre Paint et dessine une maison ».

Pendant que l'IA travaille, la souris de Windows est remplacée par un curseur noir bordé de blanc et un bandeau « L'IA contrôle ton PC » s'affiche en haut de l'écran.
Le bouton **Arrêter**, ou **Échap deux fois de suite**, interrompt la tâche en cours. Le contrôle reste activé et l'IA pourra de nouveau agir après ton prochain message. Pour le désactiver, coupe l'interrupteur.

La **vitesse des gestes** (Lente, Normale, Rapide) se choisit dans **Paramètres > Contrôle du PC**.

Dans **Paramètres > Contrôle du PC**, l'option « Demander avant chaque clic et chaque frappe » fait valider chaque action par l'IA dans une fenêtre Windows. Sans elle, l'IA agit sans demander d'accord à chaque étape, même si l'application demande d'habitude de valider les commandes. Elle peut se tromper ou se laisser influencer par un texte affiché à l'écran.
> Reste devant ton PC et ferme ce qui est privé : elle voit tout l'écran.

- Les captures sont envoyées à France Student et au fournisseur du modèle. Elles sont enregistrées dans
  tes fichiers France Student, avec un effacement prévu après un jour.
- Chaque commande compte comme un message dans ta limite du jour, et une réponse en contient 25 au plus.
- FS Plus refuse d'écrire ou de cliquer dans les terminaux, la fenêtre Exécuter et l'éditeur du registre.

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

Il lit la liste des modèles et ton réglage d'effort auprès de France Student, et l'enregistre quand tu le changes.
Il cherche aussi si une nouvelle version existe, sur GitHub. Cette recherche se coupe dans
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

<details>
<summary><b>Que voit l'IA dans le navigateur de Work ?</b></summary><br>

Quand elle utilise Browse, le texte de la page ouverte part dans la conversation, donc à France Student et
au fournisseur du modèle. Si tu es connecté à un site, elle voit ce que la page affiche. N'y laisse rien de
privé ouvert. Une page peut aussi contenir un texte écrit pour tromper l'IA : surveille ce qu'elle fait.
</details>

<details>
<summary><b>Que garde le mode Work sur mon PC ?</b></summary><br>

Les 100 dernières actions de l'IA (commandes, extraits de fichiers et résultats), dans les données de
l'application : le bouton **Effacer** les retire. Pour pouvoir annuler, il garde aussi l'ancienne version
des 200 derniers fichiers modifiés, dans `%LOCALAPPDATA%\FS Plus\work`. Work ajoute une courte consigne à
ton message quand tu changes d'agent. Le navigateur garde ses cookies dans son propre profil. Annuler ne concerne que les outils de
fichiers : ce qu'une commande a changé n'est pas annulé.
</details>

## Participer

Une idée ou un bug ? [Ouvre un ticket](../../issues/new/choose). Pour le code, tout est dans
[CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). Les formules de réfraction viennent de
[LiquidGlass](https://github.com/ybouane/liquidglass) de ybouane (MIT).
FranceStudent IA appartient à France Student et n'est pas inclus dans ce dépôt.
