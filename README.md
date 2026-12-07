<p align="center">
  <img src="docs/logo.png" width="112" alt="Logo de LisMoi">
</p>

<h1 align="center">LisMoi</h1>

<p align="center">
  <strong>Transformez vos articles et vos textes en livre audio, avec une voix naturelle.</strong><br>
  Pour les doctorants et les chercheurs, et pour les personnes dyslexiques.
</p>

<p align="center">
  Voix française ou anglaise · macOS (Apple Silicon) · Windows 10/11 · Linux — licence Apache 2.0 — 100 % hors ligne après installation
</p>

<p align="center">
  <img src="docs/captures/lecture.png" width="760" alt="LisMoi lit un paragraphe scientifique ; la phrase en cours est surlignée">
</p>

## Pour qui ?

**Les doctorants et les chercheurs.** LisMoi transforme un article, un chapitre de thèse ou vos propres brouillons en
audio, comme un livre audio :

- écouter un article scientifique en marchant ou dans les transports, plutôt que de le lire à l'écran ;
- relire son propre manuscrit à l'oreille : les répétitions, les phrases trop longues et les coquilles s'entendent
  mieux qu'elles ne se voient ;
- garder la confidentialité : un manuscrit non publié ou un article en relecture ne quitte jamais votre ordinateur.

Les textes scientifiques sont préparés pour être lus naturellement : citations, abréviations, symboles et nombres sont
traités (voir [Fonctionnalités](#fonctionnalités)).

**Les personnes dyslexiques.** Suivre le texte des yeux pendant qu'on l'écoute aide à ne pas se perdre dans les lignes
et à mieux comprendre. LisMoi surligne le passage lu, utilise une police très lisible (Atkinson Hyperlegible) et
permet de régler la taille, l'interligne et la vitesse. C'est une aide à la lecture : elle ne remplace pas un
accompagnement adapté.

## Pourquoi LisMoi ?

Lire un article scientifique quand on est dyslexique, c'est souvent se perdre dans les lignes, relire trois fois la
même phrase et finir par décrocher. Écouter le texte en le suivant des yeux aide beaucoup. Mais les outils existants
posent tous un problème :

- les lecteurs intégrés aux navigateurs et aux systèmes ont des **voix robotiques**, fatigantes au bout de quelques
  minutes ;
- les belles voix du Mac ne fonctionnent pas dans toutes les applications ;
- les services aux voix réalistes sont **en ligne, payants ou limités**, et envoient vos documents sur leurs serveurs, ce qui pose problème pour un manuscrit non publié ou un article en
  relecture.

LisMoi utilise un modèle de synthèse vocale neuronal récent ([ZONOS3-Mini](https://huggingface.co/Zyphra/ZONOS3-Mini)
de Zyphra) qui tourne **entièrement sur votre ordinateur**. La voix est fluide et expressive, et vos textes ne quittent
jamais votre machine.

## Fonctionnalités

- **Une voix naturelle, en français ou en anglais**, expressive et non robotique, et trois voix féminines françaises
  prêtes à l'emploi : Claire, Léa et Hélène.
  <!-- À COMPLÉTER : voix anglaises fournies, et règles de préparation des textes en anglais (« Fig. », « et al. »…) -->
- **La réglette de lecture** : le passage lu est surligné et suivi à l'écran. Cliquez sur une phrase pour reprendre la
  lecture à cet endroit.
- **Partout sur l'ordinateur** : copiez un texte dans n'importe quelle application (Obsidian, VS Code, un PDF, une
  page web…) et appuyez sur <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>L</kbd> (<kbd>⌘</kbd><kbd>⇧</kbd><kbd>L</kbd> sur Mac).
- **Fichiers** : .txt, .md (notes Obsidian comprises), .pdf, .docx et .html, par glisser-déposer.
- **Préparation des textes scientifiques** :
  - les appels de citation [12] sont retirés ;
  - les abréviations sont lues en entier : « Fig. 3 » devient « figure 3 », « et al. » devient « et collaborateurs » ;
  - les symboles sont verbalisés : « p ≤ 0,05 » devient « p inférieur ou égal à 0,05 » ;
  - les nombres sont lus correctement ;
  - la mise en forme Markdown et HTML est retirée.
- **Export MP3 ou WAV**, pour écouter un article comme un livre audio, plus tard, dans les transports par exemple.
- **Créateur de voix** : genre, âge, hauteur, douceur, accent, débit…
- **Clonage de voix** à partir d'un extrait de 10 à 60 secondes, avec l'accord de la personne.
- **Confort de lecture** :
  - police très lisible (Atkinson Hyperlegible), taille et interligne réglables ;
  - thème clair ou sombre ;
  - vitesse de lecture réglable de 0,75× à 2×.

<p align="center">
  <img src="docs/captures/voix.png" width="49%" alt="Créateur de voix">
  <img src="docs/captures/reglages.png" width="49%" alt="Réglages">
</p>

## Installation

Téléchargez l'installeur de votre système depuis la page [Releases](../../releases).

| Système | Fichier | Premier lancement |
| --- | --- | --- |
| **macOS 13 ou plus récent**, Mac à puce Apple (M1, M2, M3, M4…) | `.dmg` | L'application n'est pas notarisée par Apple, faute de compte développeur payant. macOS la bloque la première fois : lancez `xattr -cr /Applications/LisMoi.app` dans le Terminal, ou ouvrez Réglages Système → Confidentialité et sécurité → « Ouvrir quand même ». |
| **Windows 10 ou 11** (64 bits) | `-setup.exe` | SmartScreen peut afficher un avertissement : « Informations complémentaires » → « Exécuter quand même ». |
| **Linux** (64 bits) : Ubuntu 22.04+, Debian 12+, Fedora 38+… | `.AppImage`, `.deb` ou `.rpm` | Rien de particulier. |

Au premier lancement, LisMoi propose de **télécharger le modèle de voix (1,2 Go, une seule fois)**. Faites-le de
préférence en Wi-Fi. Si la connexion coupe, le téléchargement reprend où il s'était arrêté. Ensuite, LisMoi fonctionne
sans Internet.

## Configuration requise

| | Minimum | Recommandé |
| --- | --- | --- |
| **Système** | macOS 13 (puce Apple), Windows 10 64 bits, Linux 64 bits récent | macOS 14+, Windows 11 |
| **Processeur** | 4 cœurs récents (2018 ou plus récent) | Mac à puce Apple, ou PC avec carte graphique compatible Vulkan |
| **Mémoire vive** | 8 Go | 16 Go |
| **Espace disque** | 1,5 Go (application + modèle) | 4 Go (avec le décodeur haute qualité) |
| **Internet** | Une fois, pour télécharger le modèle | — |

Ces chiffres s'appuient sur des mesures :
- **Mémoire** : en pleine lecture, le moteur de voix occupe environ 2,2 Go de mémoire vive, et l'application quelques
  centaines de Mo. Avec 8 Go, l'ordinateur reste confortable pour travailler à côté.
- **Vitesse sur une petite machine** : sur 2 cœurs de serveur virtuel, sans carte graphique, LisMoi produit 6 minutes
  d'audio en 7 min 45 s (0,8× le temps réel). La lecture démarre après le premier passage, les suivants se préparent
  pendant l'écoute.
- **Sur un Mac à puce Apple ou un PC avec carte graphique**, le calcul est nettement plus rapide.

## Utilisation

1. **Collez un texte** dans la zone de saisie, ou **glissez un fichier** dans la fenêtre, puis cliquez sur **Lire**.
2. **Suivez la lecture** : le passage en cours est surligné. Cliquez sur une phrase pour y sauter. Raccourcis :
   <kbd>Espace</kbd> pour pause ou lecture, <kbd>←</kbd> <kbd>→</kbd> pour le passage précédent ou suivant.
3. **Depuis une autre application** : copiez le texte, puis appuyez sur <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>L</kbd>
   (<kbd>⌘</kbd><kbd>⇧</kbd><kbd>L</kbd> sur Mac). Le raccourci se change dans les Réglages.
4. **Enregistrer en MP3** : produit un seul fichier audio pour tout le texte.

### Textes longs

Il n'y a **pas de limite fixe** à la longueur d'un texte. LisMoi le découpe en passages d'une à trois phrases, les lit
les uns après les autres, puis les assemble en un seul MP3 à l'export. En pratique :
- **un article, même long** (quelques dizaines de pages) : aucun problème ;
- **plusieurs heures d'audio** : l'audio déjà préparé est gardé en mémoire, environ 650 Mo par heure. Pour un livre
  entier, découpez-le en chapitres.

## Voix et clonage

LisMoi propose trois voix féminines françaises : Claire, Léa et Hélène. Elles sont créées à partir de la voix
française du modèle en modifiant son timbre ; elles n'imitent personne. Le menu **Voix** permet d'en créer d'autres, ou
de cloner une voix à partir d'un enregistrement de 10 à 60 secondes.

**Éthique du clonage.** Le clonage n'est activé qu'après avoir confirmé que la voix est la vôtre, ou que la personne a
donné son accord. Cloner la voix de quelqu'un sans son consentement peut porter atteinte à ses droits : en France, la
voix est protégée comme attribut de la personnalité, et le RGPD peut la traiter comme une donnée biométrique.
N'utilisez pas LisMoi pour vous faire passer pour quelqu'un.

## Vie privée

- Aucune donnée n'est envoyée : textes, voix et réglages restent sur votre ordinateur.
- La seule connexion réseau est le téléchargement du modèle depuis Hugging Face, au premier lancement.
- LisMoi ne contient ni télémétrie ni statistiques d'usage.

## Désinstaller proprement

Le modèle et vos voix sont rangés dans le dossier de données de LisMoi, **pas** dans l'application :

| Système | Dossier des données |
| --- | --- |
| macOS | `~/Library/Application Support/fr.lismoi.app/` |
| Windows | `%APPDATA%\fr.lismoi.app\` |
| Linux | `~/.local/share/fr.lismoi.app/` et `~/.config/fr.lismoi.app/` |

Le plus simple : **Réglages → Stockage → Tout effacer**, puis désinstallez l'application. Sinon :
- **Windows** : cochez « Supprimer les données de l'application » dans le désinstallateur.
- **macOS** : mettez LisMoi à la Corbeille, puis lancez
  `rm -rf ~/Library/Application\ Support/fr.lismoi.app ~/Library/Caches/fr.lismoi.app ~/Library/WebKit/fr.lismoi.app`
- **Linux** : désinstallez le paquet, puis lancez
  `rm -rf ~/.local/share/fr.lismoi.app ~/.config/fr.lismoi.app ~/.cache/fr.lismoi.app`

## Comment ça marche

```
┌──────────────── Application LisMoi (Tauri) ────────────────┐
│ Interface : Svelte + TypeScript (src/)                       │
│ Cœur : Rust (core/)                                          │
│   texte → nettoyage → découpage en passages → file de        │
│   lecture → contrôle de qualité → assemblage → MP3/WAV       │
└───────────────┬──────────────────────────────────────────────┘
                │ HTTP local (127.0.0.1, port aléatoire)
┌───────────────▼──────────────────────────────────────────────┐
│ zonos3-server : moteur C++/ggml de Zyphra (MIT)              │
│ Metal (Mac) · Vulkan (Windows, Linux) · processeur           │
│ + modèle ZONOS3-Mini au format GGUF (Apache 2.0)             │
└──────────────────────────────────────────────────────────────┘
```

- **Un seul code pour les trois systèmes** : l'interface est une page web (Svelte), affichée par la vue web du système,
  et le cœur est en Rust. Tauri compile le tout en une application native légère (environ 35 Mo).
- **Le moteur n'est pas réécrit** : LisMoi embarque le serveur natif de Zyphra (`zonos3-server`, en C++ avec ggml, la
  technologie de llama.cpp) et lui envoie les passages un par un.
- **Format GGUF** : un seul fichier de modèle pour Mac (Metal), Windows et Linux (Vulkan ou processeur). Ni Python ni
  PyTorch ne sont nécessaires à l'exécution.
- **Contrôle de qualité** : comme tout modèle génératif, ZONOS3 s'arrête parfois trop tôt. LisMoi vérifie que la durée
  de chaque passage est plausible ; sinon il réessaie, puis lit phrase par phrase.

### Pourquoi 1,2 Go et non 30 Go ?

Le dépôt [`Zyphra/ZONOS3-Mini`](https://huggingface.co/Zyphra/ZONOS3-Mini) fait environ 30 Go : il contient tout ce
qui sert à **entraîner et convertir** le modèle (checkpoints PyTorch, encodeurs, version WebGPU…). Pour **lire du
texte**, LisMoi ne télécharge que les fichiers GGUF nécessaires :

| Fichier | Taille | Rôle |
| --- | --- | --- |
| `backbone-ptq.gguf` | 663 Mo | Modèle de langage audio (quantifié 4/8 bits) |
| `zac-keep2.gguf` | 452 Mo | Décodeur : transforme les codes en son (44,1 kHz) |
| `spk-encoder.gguf` | 45 Mo | Encodeur de voix (clonage) |
| `steer.gguf` | 0,2 Mo | Réglages de timbre (genre, âge, accent…) |
| `voices/*.embedding.npy` | quelques Ko | Empreintes des voix fournies |
| `zac.gguf` *(optionnel)* | 2,2 Go | Décodeur pleine taille, son un peu plus riche |

## Développement

### Prérequis

- [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 20 ou plus récent, CMake 3.21 ou plus récent, git.
- **macOS** : outils de développement Xcode (`xcode-select --install`), puis `brew install cmake node`.
- **Windows** : Visual Studio Build Tools (C++) et le [SDK Vulkan](https://vulkan.lunarg.com/). Lancez le script depuis
  Git Bash.
- **Linux** :
  - paquets : `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev libxdo-dev` ;
  - SDK Vulkan (`glslc`), ou compilez le moteur avec `--backend cpu`.

### Compiler et lancer

```bash
npm install
npm run engine          # compile le moteur Zyphra (10 à 30 min la première fois, une seule fois)
npm run tauri dev       # lance l'application en mode développement
npm run tauri build     # crée l'application et son installeur (target/release/bundle/)
cargo test -p lismoi-core   # tests du nettoyage de texte et de l'audio
```

Le moteur compilé est placé dans `src-tauri/binaries/` (ignoré par git).

### En ligne de commande

`lismoi-cli` fait la même chose que l'application, sans interface. Il partage le modèle et les voix avec
l'application.

```bash
cargo build --release -p lismoi -p lismoi-core
./target/release/lismoi-cli --download                   # télécharge le modèle
./target/release/lismoi-cli article.pdf -o article.mp3   # lit un PDF dans un MP3
./target/release/lismoi-cli --prepare-only notes.md      # affiche les passages sans les lire
```

### Problèmes fréquents

| Message | Solution |
| --- | --- |
| « Le moteur de voix n'est pas encore compilé » | Lancez `npm run engine` et attendez « Binaires prêts ». |
| `cannot find function … in module` après une mise à jour du code | Cargo n'a pas vu que des fichiers ont changé : lancez `cargo clean -p lismoi-core`, puis `find core src-tauri/src -name "*.rs" -exec touch {} +`. |
| npm bloque les scripts d'installation d'esbuild | `npm install-scripts approve esbuild` |

### Organisation du code

```
core/                     cœur Rust, sans dépendance à Tauri (testable seul)
  src/text.rs             nettoyage (PDF, Markdown, HTML, citations, abréviations) et découpage
  src/engine.rs           lancement et pilotage de zonos3-server
  src/voices.rs           bibliothèque de voix (fournies, créées, clonées)
  src/models.rs           téléchargement et suppression du modèle (révision figée)
  src/audio.rs            WAV, MP3, décodage audio, format .npy
  src/import.rs           import txt / md / pdf / docx / html
  src/lib.rs              lecture robuste d'un passage, assemblage
  src/bin/cli.rs          lismoi-cli
src-tauri/                application de bureau (commandes, raccourci global, état)
src/                      interface (Svelte 5) ; couleurs et typographie dans src/app.css
scripts/build-engine.sh   compile le moteur Zyphra pour la plateforme courante
licenses/                 textes des licences tierces
.github/workflows/        CI (vérifications) et Release (installeurs Mac, Windows, Linux)
```

## Publier une version

```bash
git tag v0.1.0
git push origin v0.1.0
```

Le workflow **Release** compile le moteur et l'application sur macOS, Windows et Linux, puis crée un brouillon de
release avec les installeurs. Relisez-le et publiez-le depuis GitHub.

Le moteur et le modèle sont figés à deux versions testées ensemble :
- `ENGINE_REV`, dans `scripts/build-engine.sh` et `.github/workflows/release.yml` ;
- `HF_REVISION`, dans `core/src/models.rs`.

Pour passer à une version plus récente de Zyphra, mettez-les à jour ensemble, puis retestez.

## Limites connues

- **PDF scannés** (images) : non pris en charge. Les mises en page en deux colonnes, les équations et les tableaux
  complexes peuvent être lus dans un ordre imparfait. Dans ce cas, copiez le passage voulu et utilisez le raccourci.
- **Une seule voix française d'origine** dans le modèle (Gaspard, masculine). Les voix féminines fournies en sont
  dérivées.
- **Mac Intel**, Windows ARM et Linux ARM : pas d'installeur pour l'instant.
- **Prononciation** : comme tout modèle génératif, ZONOS3 peut mal prononcer un mot rare ou un sigle. Baisser la
  « Variété » dans les Réglages rend la lecture plus régulière.

## Contribuer

Les retours sont les bienvenus, en particulier ceux de personnes dyslexiques, de doctorants et de chercheurs (types de
documents mal lus, vocabulaire de votre discipline mal prononcé). Ouvrez une *issue* pour signaler un
problème ou proposer une amélioration. Avant une *pull request*, vérifiez que `cargo test -p lismoi-core` et
`npm run check` passent.

## Citer LisMoi

Si LisMoi vous sert dans un travail de recherche, vous pouvez le citer : GitHub propose le bouton « Cite this
repository », grâce au fichier [`CITATION.cff`](CITATION.cff).

## Auteur

LisMoi est créé par Dimitri Filleux ([filleuxstudio.fr](https://filleuxstudio.fr)).

## Licences

LisMoi est distribué sous licence **[Apache 2.0](LICENSE)** : vous pouvez l'utiliser, le modifier et le redistribuer
librement, pour la recherche, l'enseignement, un usage personnel ou commercial, en conservant les mentions de
licence. Il s'appuie sur des composants tiers, dont le détail est
dans le fichier [NOTICE](NOTICE) et les textes complets dans [`licenses/`](licenses/) :

| Composant | Rôle | Licence |
| --- | --- | --- |
| [ZONOS3-Mini](https://huggingface.co/Zyphra/ZONOS3-Mini) (Zyphra) | Modèle de voix, téléchargé au premier lancement | Apache 2.0 |
| [zonos3.cpp](https://github.com/Zyphra/ZONOS3-Mini) (Zyphra) | Moteur de synthèse | MIT |
| [ggml](https://github.com/ggml-org/ggml) | Calcul (Metal, Vulkan, processeur) | MIT |
| [zyphra-textnorm](https://github.com/Zyphra/zyphra-textnorm) | Lecture des nombres, dates et unités | MIT (inclut NeMo, Apache 2.0) |
| [LAME](https://lame.sourceforge.io) | Encodage MP3 | LGPL (liée statiquement, sources et instructions de compilation fournies) |
| [Symphonia](https://github.com/pdeljanov/Symphonia) | Lecture des fichiers audio pour le clonage | MPL 2.0 |
| [Tauri](https://tauri.app), [Svelte](https://svelte.dev) | Application et interface | MIT / Apache 2.0 |
| [Atkinson Hyperlegible](https://www.brailleinstitute.org/freefont/) (Braille Institute) | Police | SIL OFL 1.1 |

## Remerciements

À [Zyphra](https://www.zyphra.com), qui publie ZONOS3-Mini et son moteur sous licences ouvertes, aux équipes de ggml et
de Tauri, et au Braille Institute pour la police Atkinson Hyperlegible.
