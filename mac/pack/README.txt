FS Plus pour FranceStudent IA (macOS, alpha)
============================================

FS Plus ajoute des fonctions a FranceStudent IA sur Mac :
  - Liquid Glass avec verre en direct (ce qui est derriere la fenetre est refracte)
  - le controle du PC par l'IA (souris, clavier, captures, clic par nom)
  - le mode Work (alpha, pas fini) : agents, Changes, Files, Actions, Terminal et sessions
  - le selecteur d'effort et le bouton Demander sur un passage surligne
  - le suivi des generations
  - l'epingle « Premier plan », le raccourci global Ctrl+Option+F
  - les boutons de fenetre et les mises a jour au choix

Installer
---------
1. Installe d'abord FranceStudent IA, puis ferme-la.
2. Ouvre ce disque et glisse « FS Plus » dans le dossier Applications.
3. Au premier lancement, clic droit sur « FS Plus » puis « Ouvrir ».
   Si macOS refuse : Reglages Systeme > Confidentialite et securite > Ouvrir quand meme.

FS Plus n'est pas notarie : macOS demande cette confirmation une seule fois.

Autorisations macOS
-------------------
Pour le verre en direct et le controle du PC, macOS demande des autorisations dans
Reglages Systeme > Confidentialite et securite :
  - Enregistrement de l'ecran : captures d'ecran et verre en direct.
  - Accessibilite : souris, clavier et arret par Echap deux fois de suite.
Sans elles, FS Plus reste utilisable et le verre prend une photo du fond d'ecran.
Apres avoir accorde une autorisation, rouvre FS Plus.

Utilisation
-----------
- Double-clique sur « FS Plus » : il ouvre une copie de FranceStudent IA avec l'addon.
  L'application installee n'est jamais modifiee.
- Les reglages sont dans Parametres > Apparence (section FS Plus).
- Le journal est dans ~/Library/Application Support/FS Plus/fs-plus.log.
- Pour ouvrir FranceStudent IA sans l'addon : ouvre l'application installee normalement,
  ou lance FS Plus avec la variable FS_PLUS_OFF=1.
- Apres une mise a jour de FranceStudent IA, rouvre l'application par FS Plus.

Desinstaller
------------
Supprime « FS Plus » dans Applications et le dossier
~/Library/Application Support/FS Plus.

Limites connues (alpha)
-----------------------
- L'anneau bleu autour de la souris n'existe pas sur Mac : le bandeau « Arreter » s'affiche en haut
  de la fenetre quand le controle du PC est actif.
- Le verre en direct envoie une image environ 15 fois par seconde : il peut ralentir sur les
  grands ecrans.
- Le mode Work n'a pas de navigateur integre (onglet Browse) sur Mac pour l'instant : il existe
  seulement sur Windows.
- Les liens francestudent-desktop:// peuvent ouvrir l'application officielle au lieu de FS Plus.
