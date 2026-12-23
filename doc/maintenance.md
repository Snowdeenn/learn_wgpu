# Guide de maintenance de learn_wgpu et Velum

Ce guide s'adresse à une personne qui reprend le dépôt pour corriger un bug,
ajouter une fonctionnalité ou produire une version distribuable. Il complète
les [guides d'API](README.md) et décrit le code présent, ses contraintes et les
vérifications à effectuer lors d'une modification.

État de référence : lecture du code de la révision `af0a939`, le 6 décembre 2026.
Les signatures Rust et les manifestes restent la référence après toute évolution.
Les résultats de vérification figurent à la fin de ce document.

## Sommaire

1. [Périmètre et sources de vérité](#1-périmètre-et-sources-de-vérité)
2. [Préparer un environnement](#2-préparer-un-environnement)
3. [Carte du dépôt](#3-carte-du-dépôt)
4. [Comprendre une exécution](#4-comprendre-une-exécution)
5. [Invariants à préserver](#5-invariants-à-préserver)
6. [Procédures de modification](#6-procédures-de-modification)
7. [Stratégie de validation](#7-stratégie-de-validation)
8. [Diagnostic et performances](#8-diagnostic-et-performances)
9. [Dépendances et compatibilité](#9-dépendances-et-compatibilité)
10. [Distribution et livraison](#10-distribution-et-livraison)
11. [Limites et dette technique](#11-limites-et-dette-technique)
12. [Maintenir cette documentation](#12-maintenir-cette-documentation)
13. [État des vérifications](#13-état-des-vérifications)

## 1. Périmètre et sources de vérité

Le workspace comprend deux paquets Rust, tous deux en édition 2024 :

- `learn_wgpu`, à la racine : application native de démonstration. Elle possède
  la fenêtre, la boucle winit, la simulation, les entrées et les panneaux egui.
- `velum`, dans `velum/` : bibliothèque de ressources GPU, scènes, passes,
  matériaux, dessin, texte et particules. Elle peut être intégrée à un autre hôte.

Le workspace déclare les deux comme membres par défaut. Utiliser `--workspace`
pour les contrôles globaux et `-p velum` ou `-p learn_wgpu` pour cibler un paquet.

Pour comprendre un comportement, consulter dans cet ordre :

1. L'implémentation et ses tests dans `src/` ou `velum/`.
2. Les manifestes [racine](../Cargo.toml), [bibliothèque](../velum/Cargo.toml)
   et le [verrou des dépendances](../Cargo.lock).
3. Les guides de `doc/` et la documentation Rust générée.
4. Les notes de conception, qui peuvent proposer du code non implémenté.

Le document [architecture Alpha](architecture-mix-velum-prism-alpha.md) est une
proposition historique, avec des décisions remplacées depuis. `note/` n'est pas
une liste de fonctionnalités garanties. Les modules bloom et HDR sont encore
vides dans l'état de référence.

## 2. Préparer un environnement

### Prérequis

- Rust et Cargo avec prise en charge de l'édition 2024.
- Git, notamment pour récupérer les dépendances `math` et `new_collection`.
- Une chaîne de compilation native et un éditeur de liens adaptés à la cible.
  Sous Windows/MSVC, installer les outils C++ et le SDK Windows correspondants.
- Pour le rendu et les tests GPU : un adaptateur et des pilotes compatibles.
  Le programme avec fenêtre nécessite aussi une session graphique.
- Pour le packaging Windows : PowerShell avec `Compress-Archive`.
- Pour le packaging Linux : Bash, `tar`, les outils de compilation et les
  bibliothèques nécessaires au bureau et au backend graphique utilisés.

Le dépôt ne fixe pas de toolchain avec `rust-toolchain.toml` et ne déclare pas
de `rust-version`. Rust/Cargo 1.99.0 ont été utilisés pour les vérifications de
référence ; ce constat ne définit pas la version minimale compatible.

### Premier lancement

Depuis la racine du dépôt :

```powershell
rustc --version
cargo --version
cargo fetch --locked
cargo check --locked --workspace --all-targets
cargo run --locked -p learn_wgpu
```

`--locked` interdit une mise à jour implicite de `Cargo.lock`. `--offline`
interdit les accès réseau ; il ne remplace pas le téléchargement initial.
Une absence de dépendance en cache n'est pas un défaut du code.

Le programme crée une fenêtre « Learn Wgpu ». Le contrôleur utilise les codes
physiques `KeyW`, `KeyA`, `KeyS`, `KeyD` pour déplacer la caméra. Leur inscription
sur le clavier dépend de la disposition. Les panneaux egui exposent notamment
le mode de dessin, les objets, le flou et les métriques.

### Chemins des assets

Le [point d'entrée](../src/main.rs) vérifie si un dossier `assets` se trouve à
côté de l'exécutable. Si oui, il change le répertoire courant vers ce dossier
parent. Sinon, les chargements utilisent le répertoire courant du processus.

Conséquences :

- Avec Cargo, lancer depuis la racine, où se trouve `assets/`.
- Dans un package, conserver `assets/` à côté du binaire.
- Un ancien dossier `assets/` à côté d'un binaire de développement prendrait
  priorité sur les fichiers de la racine.
- Les helpers de la bibliothèque ne reprennent pas automatiquement cette
  politique : un autre hôte doit fournir ses propres chemins.

Les shaders WGSL intégrés par `include_str!` nécessitent une recompilation
après modification. Les textures et le JSON d'atlas restent des fichiers externes.

## 3. Carte du dépôt

### Application de démonstration

- [src/main.rs](../src/main.rs) : logs, résolution des assets et boucle winit.
- [src/app/mod.rs](../src/app/mod.rs) : état de l'application.
- [src/app/events.rs](../src/app/events.rs) : initialisation, événements,
  resize, acquisition, rendu et présentation.
- [src/app/update.rs](../src/app/update.rs) : temps de frame, animations,
  simulation des particules, caméra et demande de redraw.
- [src/scene/setup.rs](../src/scene/setup.rs) : création des ressources,
  matériaux, cibles, passes, effets et contenu de démonstration.
- [src/scene/resources.rs](../src/scene/resources.rs) : types de ressources
  applicatives, handles de scène et mesures de temps.
- [src/scene/instance.rs](../src/scene/instance.rs) : objet CPU `Dummy` et
  conversion vers le format d'instance standard.
- [src/scene/render.rs](../src/scene/render.rs) : opérations de dessin,
  préparation des particules/du texte et raccord de la composition.
- [src/scene/debug_panel.rs](../src/scene/debug_panel.rs) : édition des
  paramètres et affichage des mesures.
- [src/debug/](../src/debug/) : intégration egui et construction des widgets.

Une évolution spécifique à la démonstration appartient généralement à `src/`.
Une capacité réutilisable de rendu appartient à `velum/`. La bibliothèque ne doit
pas dépendre des types de scène ni des panneaux de l'application.

### API et orchestration

- [velum/src/lib.rs](../velum/src/lib.rs) : modules publics et réexports.
- [api/velum.rs](../velum/src/api/velum.rs) : stockage et sélection des scènes.
- [api/scene.rs](../velum/src/api/scene.rs) : `Scene`, `RenderData` et accès typés.
- [api/scene_renderer/](../velum/src/api/scene_renderer/) : planning, connexions,
  activation et validation des effets. `schedule.rs` gère l'ordre,
  `connections.rs` la résolution des entrées, `validation.rs` les invariants.

### Backend GPU

Les chemins suivants sont relatifs à [velum/src/backend/](../velum/src/backend/).

- `context.rs` : device, queue, contexte par défaut et contextes explicites.
- `renderer.rs` : surface, `Frame`, `OffscreenFrame`, soumission et nettoyage.
- `buffer.rs` : allocations typées, arène, écritures et libération.
- `bindings.rs`, `binding_set/`, `bind_group.rs` : schémas, ressources liées,
  validation et API de construction.
- `pipeline/`, `shader.rs`, `material.rs`, `material_macros.rs` : descriptions,
  compilation et propriété des pipelines/matériaux.
- `target/`, `depth.rs` : cibles couleur/profondeur et redimensionnement.
- `pass/` : listes, builders, opérations render/compute et exécution.
- `geometry.rs`, `object.rs`, `phase.rs`, `sort.rs` : géométries, objets,
  phases de dessin, tri et regroupement des commandes.
- `instances/` : données CPU, uploads GPU, streams et cache de frame.
- `velum/src/standard/` : shaders et payloads 2D sous feature facultative.
- `backend/sprite/` : résolution et préparation génériques des sprites.
- `texture/`, `sampler.rs` : images, arrays, atlas et échantillonnage.
- `text/` : ressources et cycle de préparation/dessin Glyphon.
- `report.rs` : rapport de frame et comptabilisation via les types de `profiling::statistics`.

Deux chemins de dessin coexistent : les helpers de formes/sprites et le modèle
décrit `Geometry` → `Material` → `RenderObject` → `RenderPhase`. Certaines
opérations de particules utilisent encore les helpers directs. Lors d'une
correction, identifier les utilisateurs des deux chemins.

### Sous-systèmes et fichiers de support

- [effects/](../velum/src/effects/) : contrat `RenderEffect`, entrées,
  flou, composition et présentation.
- [particle/](../velum/src/particle/) : émission, stockage des canaux CPU,
  modules de simulation et préparation des sorties de rendu.
- [geometry/](../velum/src/geometry/) : primitives et tessellation CPU.
- [camera/](../velum/src/camera/) : caméra et contrôleur 2D.
- [core/resources.rs](../velum/src/core/resources.rs) : registre applicatif
  par type, propriétaires de ressources et macro `unique_resource!`.
- [registries.rs](../velum/src/registries.rs) : réexports des registres du backend.
  Il ne s'agit pas d'une deuxième copie du stockage.
- [velum/assets/shaders/](../velum/assets/shaders/) : sources WGSL.
- [velum/tests/](../velum/tests/) : tests de l'API publique, exécutés comme client
  externe de la bibliothèque.
- [velum/examples/](../velum/examples/) : programmes `offscreen` et
  `custom_instances`.
- [doc/examples/](examples/) : modules Rust compilés par le test de documentation.
- [scripts/](../scripts/) : packaging ; `target/` et `dist/` sont ignorés par Git.

## 4. Comprendre une exécution

### Initialisation

1. `main` initialise `env_logger`, choisit le répertoire de travail et lance
   winit avec `ControlFlow::Wait`.
2. `App::resumed` crée la fenêtre une seule fois tant qu'elle est conservée.
3. `Renderer::new` crée la surface, demande un adaptateur compatible, choisit
   un format annoncé par la surface avec préférence sRGB et initialise le
   contexte par défaut puis le texte. Le mode de présentation est `Fifo`.
4. `DebugManager` crée egui sur le même device et le même format de surface.
5. `scene::setup::initialize` construit les ressources persistantes, la scène,
   les passes et les particules, puis active la scène dans `Velum`.
6. `Resources` conserve notamment `Velum`, la caméra, ses buffers et les métriques.

Le renderer possède une connexion GPU explicite, clonable avec `Context`.
Pour intégrer un device existant, utiliser `context::from_raw(device, queue)`.
Les ressources et les effets reçoivent leur contexte lors de leur construction ;
plusieurs connexions peuvent coexister sans initialisation globale unique.

### Simulation et mise à jour

`about_to_wait` appelle `App::update`. Le temps réel entre appels est utilisé
pour les FPS, avec lissage exponentiel à 10 %. Le pas de simulation est limité
à `0.1` seconde ; le premier pas vaut zéro. Il n'y a pas de boucle à pas fixe.

L'update avance les sprites animés, simule les effets de particules enregistrés,
met à jour la caméra, écrit sa matrice GPU, termine l'état des entrées de la
frame puis demande un redraw. `ControlFlow::Wait` ne signifie donc pas qu'une
scène immobile cesse automatiquement de demander des images.

### Rendu d'une image

Dans `RedrawRequested`, l'application :

1. Ignore une fenêtre de taille nulle.
2. Appelle `Renderer::begin_frame` et mesure l'acquisition.
3. Si une frame existe, remet les métriques à zéro et construit l'interface egui.
4. Prépare le texte avec la taille de l'image acquise et le facteur DPI.
5. Prépare les sorties de particules, synchronise le mode de dessin et la
   source effective du flou, puis appelle `Velum::render`.
6. Encode egui sur la surface après le contenu Velum.
7. Appelle `Frame::finish` une fois, puis récupère les métriques.

`begin_frame` peut retourner `Ok(None)` pour une image sous-optimale, périmée,
masquée ou indisponible. Le renderer reconfigure la surface pour les cas
`Suboptimal` et `Outdated`. Une perte de surface ou une erreur de validation
retourne une erreur ; l'application actuelle quitte alors la boucle.

### Ordre réel des passes de démonstration

Le planning construit dans `scene/setup.rs` est le suivant :

1. Objets sur la cible `Scene`, effacée en noir, avec profondeur.
2. Texte de scène sur cette même cible, chargée avec `Load`.
3. Particules sur `Particles source`, effacée en transparent.
4. Bloc de passes du flou connecté à la source des particules.
5. Composition des particules sur `Scene`, en préservant son contenu.
6. Présentation de `Scene` vers la surface.
7. Overlay egui, encodé directement par l'application après ce planning.

Le flou concerne ainsi les particules, pas l'intégralité des objets ni le texte.
Changer l'ordre ou les `LoadOp` peut effacer un résultat précédent ou flouter
un contenu supplémentaire. Le tri d'une phase ne réordonne jamais ces passes.

Voir [architecture](architecture.md), [passes](passes.md) et
[scènes](scene-renderer.md) pour les contrats détaillés.

## 5. Invariants à préserver

### 5.1 Propriétaires et identifiants

Un ID permet un accès ; sa copie ne prolonge pas la présence d'une ressource
dans son registre. `OwnedResource<H>` retire l'entrée à sa destruction.
`share()` le transforme en propriétaire partagé ; le dernier `SharedResource`
détruit retire l'entrée. Ne pas fabriquer plusieurs propriétaires indépendants
du même ID : utiliser le partage prévu.

La scène conserve les propriétaires nécessaires dans `RenderData`, notamment
via le helper `keep` de `setup.rs`. Une opération qui garde seulement un ID
nécessite un propriétaire vivant ailleurs. Certaines descriptions, par exemple
`Material`, gardent explicitement des propriétaires partagés de dépendances.

Après retrait, un `Arc` déjà obtenu peut encore conserver un objet, alors que
la résolution de son ID échoue. Ne pas assimiler présence physique de cet objet
et validité de l'entrée du registre.

Les IDs de scènes, effets et données doivent être utilisés avec leur stockage
d'origine. Le contrôle de provenance n'est pas uniforme entre toutes les API.

### 5.2 Emprunts et verrous

`Resources` utilise des `RefCell`, pas des verrous multithreads. Un emprunt
mutable et un autre emprunt du même type simultanés provoquent une panique.
Réduire leur portée avec des blocs ; copier un petit handle avant de rappeler
un service qui emprunte à nouveau le conteneur.

Les registres GPU utilisent souvent `RwLock`. Le registre générique extrait les
anciennes ressources sous verrou puis les détruit après libération du verrou :
leur destruction peut retirer des dépendances du même registre. Préserver cette
propriété lors d'un changement de `replace` ou `remove`.

Les particules sont autonomes ; chaque `ParticleSystem` conserve des références
faibles vers ses effets, avec appartenance exclusive à un système vivant.
Les callbacks de `for_each_prepared_effect` et `with_prepared_effect` sont appelés
sans verrou : les sorties sont extraites puis restaurées par RAII. Une visite
imbriquée saute la sortie déjà empruntée ; une nouvelle préparation a priorité
sur sa restitution. Les modules de simulation restent exécutés sous le verrou
de leur effet et ne doivent pas rappeler l'API de ce même effet.

### 5.3 Cycle de frame et durée de vie des uploads

Une frame possède son encodeur et sa vue de sortie. En cas d'erreur d'encodage,
la détruire sans `finish` : soumettre un résultat partiel ne constitue pas une
récupération valide.

Dans `renderer.rs`, `FrameCleanup` est placé **après** l'encodeur dans les champs.
À l'abandon, l'encodeur doit être détruit avant que les ressources de frame
puissent être recyclées. Le nettoyage remet à zéro instances et texte et
abandonne les ressources temporaires ; une frame soumise est marquée comme telle.
Un refactoring de l'ordre des champs peut casser cette garantie.

Les uploads sont effectués pendant la préparation/description des commandes.
Ne pas recycler une allocation encore référencée par l'encodeur. Les chemins
bas niveau qui contournent les wrappers doivent assurer eux-mêmes ce cycle.

Rapports, texte et certains caches sont globaux ou locaux au thread. Ne pas
supposer que plusieurs frames entrelacées disposent de cycles indépendants.

### 5.4 Planning et connexions d'effets

`add_effect` enregistre un effet mais ne le programme pas. Il faut le raccorder
avec `connect` et insérer son bloc avec `append_effect` ou les API de planning.
`add_pass`, à l'inverse, ajoute une passe locale à la fin du planning.

Le planning conserve chaque bloc d'effet dans l'ordre de sa `PassList`, sans
duplication ni séparation. Modifier les passes internes après insertion peut
invalider ce bloc. Le producteur actif d'une connexion doit précéder son
consommateur. Les cycles sont refusés.

Toutes les préparations d'effets précèdent l'encodage du planning. `prepare`
valide les entrées, actualise les paramètres et les bindings ; il n'exécute pas
les passes. Les dépendances cachées dans une opération locale ou un shader ne
sont pas automatiquement découvertes.

Un effet désactivé peut relayer une entrée grâce à `bypass_input`. Un consommateur
local qui conserve directement `effect.output()` ne suit pas ce relais. Dans la
démo, `scene::render::render` appelle `resolve_source(Output(blur))` puis
`CompositeEffect::set_source` à chaque image pour cette raison.

### 5.5 Redimensionnement et révisions

`Renderer::resize` ignore la taille nulle, reconfigure la surface et actualise
les cibles `TargetSize::Window` du contexte par défaut. Les cibles fixes ne
changent pas. Un hôte hors écran appelle explicitement
`target::resize` sur les cibles possédées si nécessaire, ou les suivre avec
`Renderer::track_window_target`.

Un ID de cible peut rester stable alors que sa texture et sa vue sont remplacées.
Un clone de `RenderTarget` partage la cible ; récupérer sa texture courante après
resize. Les bindings dépendant d'une cible doivent suivre sa révision ; un ancien
instantané de texture ou bind group ne devient pas automatiquement la nouvelle texture.

Employer la taille de l'image acquise pour les attachments et egui. La taille
de la fenêtre peut avoir changé depuis cette acquisition. Réactualiser également
caméra, profondeur, texte et paramètres dépendant de la résolution.

### 5.6 Contrat CPU / WGSL

Le format Rust, l'alignement, le stride, les offsets, le schéma de bindings et
les déclarations WGSL forment un seul contrat. Chaque payload de `velum::standard`
a son shader associé dans `velum/src/standard` ; les tests vérifient les champs,
les offsets, les alignements, les tailles et les strides indépendamment. Pour un format personnalisé, suivre `InstanceSource`, `GpuInstance`
et les descriptions de `InstanceBinding`.

Utiliser des données GPU compatibles `bytemuck::Pod`, avec représentation et
padding explicites. Une compilation Rust réussie ne valide pas à elle seule
le layout WGSL ni la compatibilité des ressources d'un draw.

Ne pas mélanger devices, formats d'attachments, nombres d'échantillons ou types
de vues incompatibles. Les emplacements de bindings peuvent être clairsemés :
ne pas les renuméroter arbitrairement en supposant qu'ils sont consécutifs.

### 5.7 Tri, transparence et profondeur

La phase trie ses commandes et regroupe les dessins compatibles en respectant
sa politique. Elle ne crée pas une passe GPU et ne déplace pas les objets dans
une autre phase. Pour des transparents, vérifier conjointement ordre, blending,
test de profondeur et écriture de profondeur.

`Dummy` calcule sa profondeur à partir du point de contact au sol, avec Y positif
vers le bas et une plage actuellement fixée à `[-10_000, 10_000]`. Les pipelines
opaques de la démo disposent d'un comportement de découpe alpha et de profondeur.
Un changement de shader peut donc modifier l'occlusion même sans changer le tri.

### 5.8 Particules et texte

Les canaux des particules sont stockés dans des vecteurs parallèles. Les éléments
vivants occupent `0..alive_count`. Toute nouvelle propriété doit être initialisée,
redimensionnée, réinitialisée au respawn et échangée lors de la suppression d'une
particule. Oublier un échange associe la propriété à une autre particule.

Les modules déclarent leurs lectures/écritures par masque. Leur ordre dans la
description détermine l'ordre d'exécution. Simulation et préparation graphique
sont séparées : préparer ne doit pas avancer la simulation. Les sorties sont
préparées une fois puis parcourues par catégories de dessin.

Le texte suit un cycle préparation → dessin → soumission ou abandon. Sa
préparation dépend de la caméra, du DPI et de la résolution. Un appel de rendu
texte ne remplace pas la préparation. Voir [texte et particules](texte-camera-particules.md).

## 6. Procédures de modification

### Corriger un comportement de démonstration

1. Repérer l'étape concernée : événements, update, setup ou render.
2. Reproduire avec un nombre réduit d'objets/particules et des paramètres connus.
3. Vérifier si le paramètre est lu chaque frame ou copié à la construction.
4. Corriger le niveau propriétaire du comportement ; actualiser les panneaux
   egui si le paramètre est éditable.
5. Ajouter un test de non-régression si la logique le permet, puis exécuter les
   contrôles adaptés de la section 7.

### Ajouter une passe ou un effet

1. Pour une simple opération locale, utiliser les builders de `backend::pass`.
   Pour un ensemble réutilisable de passes et ressources, implémenter `RenderEffect`.
2. Déclarer les entrées, l'output, le relais éventuel et les ressources possédées.
3. Actualiser bindings et uniforms dans `prepare`, sans soumettre de commandes.
4. Enregistrer, connecter et placer explicitement le bloc dans le planning.
5. Pour une passe locale consommatrice, résoudre la sortie effective si l'amont
   peut être désactivé.
6. Vérifier activation/désactivation, resize, entrée absente ou incompatible,
   suppression et abandon de frame.

Partir de l'[exemple d'effet compilé](examples/effet_custom.rs) et du
[guide dédié](effet-personnalise.md). Ne pas modifier le contenu de la `PassList`
d'un effet déjà programmé sans reconstruire le planning correspondant.

### Ajouter un shader, un matériau ou un type d'instance

1. Définir les données GPU et les emplacements de bindings.
2. Modifier ensemble shader, schéma, pipeline et producteurs de données.
3. Vérifier le format de cible, le blending, la profondeur et le multisampling.
4. Conserver les propriétaires des pipelines, matériaux et ressources liées.
5. Tester une instance, plusieurs instances, les plages non nulles et les cas
   invalides ; compléter par un test de pixels si le résultat visuel est en jeu.

Les guides [pipelines](pipelines.md) et [matériaux](materials.md) détaillent ce
chemin. [custom_instances.rs](../velum/examples/custom_instances.rs) montre un
objet applicatif avec son propre payload GPU.

### Ajouter un canal ou un module de particules

1. Définir le canal dans `particle/data.rs` et son bit dans `ParticleMask`.
2. L'exposer dans la vue, puis adapter construction et `resize`.
3. Adapter `spawn_particles` et `kill_expired_particles` dans `particle/effect.rs`.
4. Déclarer les masques du module et sa place dans les listes init/update/render.
5. Maintenir les ressources GPU du module en vie, par exemple avec les adaptateurs
   de conservation de propriétaires déjà utilisés par les modules de rendu.
6. Tester respawn, compaction, absence de particules, valeurs limites de `dt`
   et absence de NaN pour les cas géométriques dégénérés.

Les tests existants de `particle/modules/tests.rs` servent de modèles : ils
vérifient notamment intégration, frottement, collision, courbes et traînées.

### Ajouter ou remplacer une texture

1. Ajouter le fichier dans `assets/textures/` et modifier les chemins de setup.
2. Pour un array, garder des dimensions identiques entre couches et respecter
   les limites du device. L'ordre des fichiers fixe l'ordre des couches.
3. Pour un atlas, vérifier les rectangles `x`, `y`, `width`, `height` du JSON
   et les UV calculés par `atlas` et conservés par `AtlasRegionHandle`.
4. Conserver le propriétaire de la texture et raccorder le matériau adéquat.
5. Tester le chargement depuis la racine puis depuis un package lancé ailleurs.

Le JSON est lu comme une liste de rectangles nommés. La validation refuse les
rectangles vides ou débordants ; ne pas supposer que le nom remplace à lui seul
les indices de régions utilisés par l'application.

### Faire évoluer l'API publique

Modifier l'implémentation, les réexports de `lib.rs` et les macros ensemble.
Les tests d'intégration sont particulièrement utiles pour détecter les imports
privés ou les chemins de macros qui fonctionnent seulement à l'intérieur du crate.
Certaines macros nécessitent encore des dépendances dans le projet appelant,
comme `paste` ; vérifier ce point avec un exemple externe.

Mettre à jour les exemples compilés et les guides concernés. Préférer les
variantes `try_` lorsqu'une erreur doit être traitée par l'appelant. Conserver
les validations transactionnelles : une modification refusée ne doit pas laisser
le renderer ou un matériau dans un état partiellement modifié.

## 7. Stratégie de validation

Toutes les commandes suivantes se lancent depuis la racine. Retirer `--offline`
si les dépendances n'ont pas encore été téléchargées.

### Contrôles courants sans exécution GPU

```powershell
cargo check --offline --locked --workspace --all-targets
cargo test --offline --locked --workspace
cargo doc --offline --locked -p velum --no-deps
```

`check --all-targets` compile aussi tests et exemples. `cargo test --workspace`
exécute les tests ordinaires et les doctests, mais laisse les tests marqués
`#[ignore]` de côté. La documentation Rust est créée sous
`target/doc/velum/index.html`.

Pour une correction ciblée :

```powershell
cargo test --offline --locked -p velum particle::
cargo test --offline --locked -p velum --test public_api
cargo test --offline --locked -p velum --test material_api
cargo test --offline --locked -p velum --test documentation
cargo test --offline --locked -p velum --doc
```

Choisir les filtres correspondant au changement. Un test Rust de logique CPU
ne démontre pas qu'un shader produit les bons pixels.

### Couverture existante

- Tests unitaires de `scene_renderer` : blocs, cycles, ordre des producteurs
  et modifications des passes internes.
- Tests unitaires du backend : formats de surface, cache d'instances, handles
  périmés, propriété partagée, compteurs et grandes plages de batches.
- Tests unitaires des particules et du flou : simulation, canaux, noyaux et
  validation des shaders de particules.
- `public_api.rs` : sélection de scène, données typées, métadonnées et builders.
- `material_api.rs` : schémas, erreurs sans contexte GPU, tessellation et rapports.
- `global_registries.rs` : identité du stockage backend/réexports et durée de vie.
- `documentation.rs` : compilation des trois modules de `doc/examples/` et
  conformité du trait d'effet. Il ne lance pas leurs constructeurs GPU.
- `material_gpu.rs` : deux tests ignorés couvrant notamment matériaux,
  géométries, bindings, contextes, compute, resize, texte et abandon de frame.
- Test GPU unitaire du backend : framebuffer, profondeur, cycle de ressources
  et régressions du flou, dont les helpers vivent dans `effects/blur/gpu_tests.rs`.
- Test GPU de l'application : phase d'objets avec formes et types de sprites,
  nécessitant les assets de démonstration.

### Tests GPU explicites

```powershell
cargo test --offline --locked -p velum --lib -- --ignored --test-threads=1
cargo test --offline --locked -p velum --test material_gpu -- --ignored --test-threads=1
cargo test --offline --locked -p learn_wgpu -- --ignored --test-threads=1
```

Ces commandes requièrent un adaptateur fonctionnel. Le dernier test doit trouver
les assets de la racine. L'exécution séquentielle limite les interactions avec
les états globaux ; un binaire de test reste un processus distinct des autres.

Pour reproduire hors fenêtre et écrire le résultat dans un dossier existant :

```powershell
cargo run --offline --locked -p velum --example offscreen --features standard -- target/velum-offscreen.png
cargo run --offline --locked -p velum --example custom_instances
```

L'exemple `offscreen` rend trois images successives : flou actif, relais sans
flou, puis redimensionnement avec flou actif. Il sauvegarde la dernière image.
L'absence de fenêtre ne supprime pas le besoin d'un adaptateur GPU.

### Validation manuelle selon le changement

- **Fenêtre ou resize** : redimensionnements répétés, minimisation/restauration,
  passage entre écrans à DPI différents si disponibles, fermeture normale.
- **Matériaux ou shaders** : formes, texture individuelle, array, atlas,
  animation, découpe alpha, transparence et profondeur.
- **Effets** : activation/désactivation, paramètres extrêmes, source correcte
  après resize et absence d'image figée lors du relais.
- **Particules** : émission sur plusieurs cycles, saturation de capacité,
  disparition/respawn, stabilité des traînées et du nombre de dessins.
- **Texte** : position monde/écran, DPI, zoom, redimensionnement et frame abandonnée.
- **Packaging** : lancement du dossier complet depuis un autre répertoire.

Conserver dans la revue les commandes exécutées, leur résultat et les contrôles
manuels réalisés. Une absence d'environnement GPU doit être indiquée comme
contrôle non effectué, pas comme réussite du rendu.

## 8. Diagnostic et performances

### Obtenir un rapport exploitable

Sous PowerShell, pour un lancement diagnostique :

```powershell
$env:RUST_LOG = 'info,wgpu_core=warn,wgpu_hal=warn'
$env:RUST_BACKTRACE = '1'
cargo run --offline --locked -p learn_wgpu
```

Ces variables restent dans la session PowerShell ; rétablir leurs valeurs
précédentes après le diagnostic si nécessaire. Pour un ticket, noter la révision,
la commande, le système, le GPU/pilote, le message complet et les étapes minimales.
Sur une régression graphique, joindre aussi résolution, DPI, mode de dessin
et réglages de flou. Ne pas conclure sur une seule variation de FPS.

### Chercher selon le symptôme

- **Échec avant la fenêtre** : manifeste, cache Cargo, chaîne native ou création
  de la boucle winit. Relancer `cargo check` pour séparer compilation et exécution.
- **Échec de création du renderer** : consulter `RendererInitError` et sa cause
  surface/adaptateur/device/texte. Ne pas imposer un format absent des capacités.
- **Fichier introuvable** : examiner le répertoire courant, le dossier à côté du
  binaire et les chemins de `scene/setup.rs`.
- **ID introuvable** : retrouver son propriétaire et la portée de son `Drop`.
  Vérifier ensuite le stockage d'origine et une éventuelle suppression explicite.
- **Texte visible, objets absents** : vérifier update, buffer caméra, matériau,
  géométrie et préparation des instances. Le texte utilise un autre chemin.
- **Écran noir après une nouvelle passe** : contrôler destination, ordre,
  `LoadOp::Clear`/`Load`, connexions et soumission finale.
- **Flou désactivé mais image figée** : vérifier le raccord de composition avec
  `resolve_source`, puis les révisions des ressources liées.
- **Résultat faux après resize** : chercher une vue, un `Arc`, un binding ou une
  matrice calculés à l'ancienne taille.
- **Panique d'emprunt** : rechercher des emprunts `Resources` imbriqués du même
  type ; réduire leurs portées avant d'appeler un autre service.
- **Blocage après retrait de ressource** : vérifier un `Drop` ou callback appelé
  sous un verrou du registre qui tente d'acquérir ce même verrou.

Les types et chemins d'erreurs sont détaillés dans [diagnostic.md](diagnostic.md).
Certaines erreurs d'effet deviennent du texte dans `ScheduleError` : ne pas
compter sur un downcast conservant systématiquement le type initial.

### Interpréter les mesures

`FrameTimings` sépare simulation des particules, préparation, encodage et
acquisition. `CpuTiming` conserve la dernière valeur et une moyenne exponentielle.
La mesure de préparation de l'application vise les particules ; celle d'encodage
entoure `velum.render` et inclut donc la préparation des effets effectuée dedans.

`backend::report` expose les compteurs de rendu et d'upload dans
`FrameReport::statistics`, ainsi que les diagnostics et les états `Recording`,
`Submitted`, `Abandoned`. Les uploads d'instances ont leurs propres compteurs,
distincts des écritures de buffers ordinaires et des instances dessinées. Un
rapport abandonné conserve les compteurs des commandes encodées.

Les statistiques de buffers sont propres à chaque allocateur et ne représentent
pas la VRAM totale. Les textures, copies CPU et allocations internes de dépendances
ont d’autres coûts. Les compteurs ne décrivent pas tous
les appels externes ; Glyphon expose des invocations de dessin, pas son détail
interne, et egui n'est pas entièrement comptabilisé par Velum.

`finish(true)` attend une soumission sur le CPU, avec un timeout. Cette durée
inclut l'attente observée et ne fournit pas un temps GPU par timestamps. Activer
cette mesure peut modifier fortement le débit. Comparer les performances avec
les mêmes paramètres et, pour le débit représentatif, un build `--release`.

Avant d'optimiser, relever séparément acquisition, simulation, préparation,
encodage, nombre de passes/draws et volume d'uploads. Tester plusieurs tailles de
lots ; une optimisation de batching ne doit pas changer l'ordre des transparents.

## 9. Dépendances et compatibilité

Les dépendances communes se déclarent dans `[workspace.dependencies]` du manifeste
racine. `velum/Cargo.toml` les reprend avec `workspace = true` ; les dépendances
egui de la démo sont déclarées dans le paquet racine.

Les repères déclarés lors de la rédaction comprennent wgpu `30.0.1`, winit
`0.30.13`, egui/egui-winit/egui-wgpu `0.37.0` et Glyphon `0.12.0`. Il s'agit des
contraintes des manifestes ; `Cargo.lock` fixe la résolution exacte. Les dépendances
Git `math` et `new_collection` ont aussi leur révision résolue dans ce verrou.

Pour une mise à jour :

1. Choisir la dépendance visée et lire les changements nécessaires à son intégration.
2. Modifier le manifeste si nécessaire, puis actualiser le verrou de façon ciblée,
   par exemple `cargo update -p wgpu` pour le paquet concerné.
3. Examiner le diff de `Cargo.lock`, y compris les révisions Git et les dépendances
   transitives. Utiliser `cargo tree -d` pour repérer les versions dupliquées.
4. Compiler tous les targets, exécuter les tests CPU et les tests GPU pertinents.
5. Pour wgpu/Glyphon/egui, vérifier aussi les types partagés, bindings, surface,
   texte, DPI et intégration de l'overlay.
6. Recréer et essayer les packages des plateformes réellement ciblées.

Deux versions de wgpu peuvent produire des types incompatibles même si les noms
sont identiques. Une intégration dans un autre dépôt doit aligner ses dépendances
sur celles de Velum. Éviter une mise à jour générale du verrou pour une simple
correction de documentation ou de logique locale.

## 10. Distribution et livraison

Les instructions destinées à l'utilisateur du package sont dans
[PACKAGING.md](../PACKAGING.md). Les scripts construisent le paquet
`learn_wgpu` en release avec `--locked`, copient le binaire, les assets et ce
fichier, puis créent une archive.

Sous Windows :

```powershell
./scripts/package.ps1
```

Sorties : `dist/windows-x86_64/` et `dist/windows-x86_64.zip`.

Sous Linux :

```bash
bash scripts/package.sh
```

Sorties : `dist/linux-x86_64/` et `dist/linux-x86_64.tar.gz`. Le script utilise
`target/linux` sauf si `CARGO_TARGET_DIR` a déjà été défini. L'archive conserve
le droit d'exécution du programme.

Les noms de dossiers indiquent x86_64, mais les scripts ne passent pas de
`--target` à Cargo : ils utilisent la cible de l'environnement. Ils ne constituent
pas une chaîne de compilation croisée. Le script Windows attend en outre le
binaire sous `target/release`, sans prendre en compte un autre `CARGO_TARGET_DIR`.

Les copies se font dans des destinations existantes sans purge préalable.
Après retrait ou renommage d'un asset, contrôler l'absence de fichiers obsolètes
dans le package ; une archive peut sinon masquer un oubli dans les sources.

### Avant de livrer

1. Relire le diff et vérifier que les sources, assets et `Cargo.lock` nécessaires
   sont inclus, sans intégrer `target/` ou `dist/` au code source.
2. Exécuter les contrôles de la section 7 adaptés au changement.
3. Reconstruire le package natif sur chaque cible prise en charge.
4. Décompresser l'archive dans un dossier distinct et lancer le binaire depuis
   un autre répertoire pour vérifier les assets et les chemins.
5. Vérifier fenêtre, resize, texte, sprites, particules et flou sur la machine cible.
6. Conserver l'archive avec sa révision source, la toolchain et la plateforme de
   compilation pour permettre de reproduire ou de revenir à une version précédente.

Les exigences glibc et runtime Windows dépendent du binaire produit. Les indications
de `PACKAGING.md` sur le package déjà construit doivent être revérifiées après
un changement de machine ou d'image de compilation. Un build WSL réussi ne prouve
pas le bon rendu sur un bureau Linux.

## 11. Limites et dette technique

Les contraintes suivantes doivent guider les évolutions, sans être considérées
comme des fonctions déjà disponibles :

- **Rendu standard 2D** : la feature `standard` fournit trois payloads 2D spécialisés, indépendants du backend.
  Les objets décrits acceptent des formats GPU personnalisés ; un renderer 3D
  complet et son tri par vue ne sont pas fournis automatiquement.
- **État global** : registres partagés entre scènes et instances de `Velum`,
  contexte par défaut unique, texte et caches au cycle limité. Le multidevice
  n'est pas raccordé uniformément par tous les helpers.
- **Récupération d'erreurs** : une partie des builders utilise encore assertions,
  `unwrap` ou `expect`. La démo quitte sur certaines erreurs de surface/rendu ;
  elle n'implémente pas une reconstruction complète après perte de device.
- **Entrées egui** : `DebugManager::handle_event` retourne une indication de
  capture, mais `App::window_event` n'exploite pas actuellement ce booléen pour
  filtrer le contrôleur. Vérifier ce chemin avant d'ajouter des raccourcis ou
  interactions qui supposent une capture exclusive par l'interface.
- **Dépendances graphiques explicites** : les lectures cachées d'une passe ne
  sont pas inférées ; la validation d'alias ne couvre pas toute l'analyse des
  sous-ressources GPU.
- **Mémoire conservée** : libérer une ressource logique ne force pas l'arène
  ou le cache à rendre immédiatement ses pages au système.
- **Effets futurs** : bloom, HDR et tone mapping complet restent à construire.
- **Reproductibilité** : absence de toolchain figée et de workflow CI versionné
  dans l'état de référence. Les commandes de ce guide sont une procédure locale,
  pas une garantie qu'elles sont lancées à chaque commit.
- **Packaging** : chemins et noms de cible supposent l'environnement attendu ;
  les scripts ne testent ni le rendu ni la compatibilité des machines de destination.

Les commentaires `TODO` constituent des pistes localisées, pas une spécification.
Les valeurs de profondeur et la coexistence des chemins de dessin directs/décrits
méritent notamment une attention lors de leur unification.

## 12. Maintenir cette documentation

Mettre à jour la documentation dans le même changement que le comportement :

- Nouveau point d'entrée ou modification du cycle : ce guide et
  [demarrage.md](demarrage.md).
- Scènes, planning ou relais : [scene-renderer.md](scene-renderer.md),
  [effets.md](effets.md) et exemples associés.
- Ressources, buffers ou propriété : [ressources.md](ressources.md).
- Pipeline, bindings ou matériaux : [pipelines.md](pipelines.md),
  [materials.md](materials.md) et tests d'API externe.
- Texte, caméra ou particules : [texte-camera-particules.md](texte-camera-particules.md).
- Nouvelle erreur ou nouvelle limite : [diagnostic.md](diagnostic.md).
- Nouveau symbole public : rustdoc et [reference.md](reference.md).
- Changement de distribution : [PACKAGING.md](../PACKAGING.md), scripts et README.

Un exemple complet de `doc/examples/` doit être déclaré dans
`velum/tests/documentation.rs` pour rester compilé. Les fragments isolés des
guides ne sont pas tous compilés : les relire explicitement lors d'un changement
de signature. Ne pas présenter une proposition de `note/` comme une fonction
disponible sans vérifier son implémentation.

## 13. État des vérifications

Vérifications effectuées le 6 décembre 2026 sur les sources de référence, sous
Windows avec Rust/Cargo 1.99.0 :

- `cargo check --offline --locked --workspace --all-targets` : réussi.
- `cargo test --offline --locked --workspace` : 43 tests ordinaires et 3 doctests
  réussis ; 4 tests GPU ignorés, aucun échec.
- `cargo doc --offline --locked -p velum --no-deps` : réussi.
- Liens locaux des trois fichiers de documentation ajoutés ou modifiés :
  74 destinations de fichiers ou dossiers vérifiées ; sommaire contrôlé séparément.

Les avertissements observés comprennent les réexports inutilisés des modules
vides bloom/HDR et l'impossibilité de créer certains liens physiques dans le
cache incrémental, remplacés par des copies. Ces avertissements n'ont pas empêché
les contrôles de réussir.

Cette validation de documentation ne constitue pas une nouvelle qualification
visuelle des plateformes : les tests GPU ignorés, le lancement interactif et la
reconstruction des packages ne sont pas inclus dans ces résultats.
