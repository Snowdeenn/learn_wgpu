# Documentation de Velum

Cette documentation décrit l'API publique présente dans ce dépôt. Elle ne décrit
pas une API future : les notes dans `note/` sont des documents de conception et
peuvent contenir des propositions non implémentées. Les signatures du code et
la documentation Rust générée restent la référence exhaustive.

Velum est une bibliothèque de rendu Rust, construite sur wgpu. Elle fournit un
backend, des scènes persistantes, un ordre explicite de passes, des commandes
de dessin et des effets raccordables. Elle ne décide ni du gameplay, ni de la
navigation de l'application, ni de notions imposées de monde/VFX/HUD.

## Parcours conseillé

Pour reprendre le code, commencer par le [guide de maintenance](maintenance.md) :
il couvre l'environnement, la carte des fichiers, les invariants, les procédures
de modification, les tests et la livraison de l'application de démonstration.

1. [Architecture et flux](architecture.md) : vocabulaire et responsabilités.
2. [Démarrage et cycle de frame](demarrage.md) : initialisation et rendu.
3. [Scènes et SceneRenderer](scene-renderer.md) : stockage, planning, activation.
4. [Ressources et données](ressources.md) : propriété, partage, handles et buffers.
5. [Passes et opérations](passes.md) : rendu, compute et intégrations directes.
6. [Commandes, phases et dessin](dessin.md) : formes, sprites, tri et batching.
7. [Effets et connexions](effets.md) : paramètres, relais et validations.
8. [Créer un effet personnalisé](effet-personnalise.md) : exemple complet.
9. [Pipelines, shaders et bindings](pipelines.md) : configuration GPU.
10. [Texte et caméra](texte-camera-particules.md), puis [particules](particules.md).
11. [Erreurs, diagnostic et limites](diagnostic.md).
12. [Index de l'API publique](reference.md).
13. [Géométries, matériaux et objets de rendu](materials.md).

## Exemples exécutables

- [Première fenêtre](../velum/examples/minimal_window.rs) :
  `cargo run --locked -p velum --example minimal_window` ; fond bleu sans assets.
- [Rendu hors écran](../velum/examples/offscreen.rs) :
  `cargo run --locked -p velum --example offscreen --features standard -- /tmp/velum-offscreen.png`.

## Exemples de construction compilés

- [Scène avec une source, un flou et une présentation](examples/scene_minimale.rs).
- [Effet personnalisé possédant ses ressources et sa passe](examples/effet_custom.rs).
- [Pipeline et opération avec shader WGSL intégré et uniforme](examples/pipeline_custom.rs).
- [Description et gestion des instances de particules](examples/particules.rs).
- [Module de simulation externe](examples/module_particules.rs).

Ces fichiers sont des modules Rust compilés par `velum/tests/documentation.rs`.
La compilation vérifie les signatures et les imports ; elle ne remplace pas
l'exécution GPU. Leurs fonctions de construction nécessitent un backend déjà
initialisé. Les autres extraits des guides sont des fragments contextualisés :
les variables comme `format`, `resolution` et `frame` viennent de l'hôte.

## Vérification et référence générée

Depuis la racine du dépôt :

```powershell
cargo check --offline --workspace --all-targets
cargo test --offline -p velum --lib --tests
cargo test --offline -p velum --doc
cargo test --offline -p velum --lib -- --ignored
cargo doc --offline -p velum --no-deps
```

Le test ignoré nécessite un adaptateur GPU. La documentation Rust est produite
dans `target/doc/velum/index.html`. Les commandes peuvent omettre `--offline`
si les dépendances ne sont pas encore disponibles localement.

Le workspace contient deux paquets : `velum`, la bibliothèque dans `velum/`,
et `learn_wgpu`, le banc de test à la racine qui dépend de cette bibliothèque.
Les tests, exemples exécutables et shaders de Velum sont dans son crate ; les
textures de démonstration restent dans `assets/textures/` à la racine.

`cargo run -p learn_wgpu` lance le banc de test depuis la racine.
`cargo run -p velum --example offscreen --features standard -- /tmp/velum-offscreen.png` lance
l'exemple sans fenêtre. Voir le guide de démarrage pour utiliser le crate
depuis un autre projet.

## Documentation des modules et fichiers

La carte des fichiers et leurs responsabilités se trouve dans la
[section 3 du guide de maintenance](maintenance.md#3-carte-du-dépôt).
Les pages rustdoc des modules publics présentent leur rôle et leur cycle
d’utilisation ; les fichiers privés restent des détails d’implémentation.

Pour maintenir la documentation avec le code :

- Ajouter une introduction `//!` à tout nouveau module public : rôle, point
  d’entrée, dépendances et contraintes de cycle de vie.
- Documenter avec `///` les types et fonctions publics, leurs unités, valeurs
  par défaut significatives, préconditions, erreurs et panics éventuels.
- Donner les chemins publics réexportés, plutôt que les chemins internes privés.
- Placer les exemples d’intégration autonomes dans `velum/examples/` et les
  exemples de construction dans `doc/examples/`, avec un module correspondant
  dans `velum/tests/documentation.rs` pour vérifier l’API externe.
- Corriger les guides lorsqu’une limitation est levée ; distinguer les fonctions
  utilisables des propositions de conception.

La référence générée expose toutes les signatures publiques. La couverture des
commentaires par symbole reste progressive : les introductions de modules ne
remplacent pas encore une description détaillée de toutes les options de builders.
