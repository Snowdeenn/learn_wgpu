# learn_wgpu / Velum

Ce dépôt contient **Velum**, une bibliothèque de rendu Rust fondée sur wgpu,
et **learn_wgpu**, une application de démonstration avec scènes 2D, sprites,
texte, particules, flou et interface de diagnostic egui.

## Construire et lancer

Depuis la racine, avec Rust/Cargo, Git et un environnement graphique compatible :

```powershell
cargo fetch --locked
cargo check --locked --workspace --all-targets
cargo run --locked -p learn_wgpu
```

Le premier téléchargement nécessite l'accès au registre Cargo et aux dépôts Git
des dépendances. Les commandes suivantes peuvent utiliser `--offline` si tout
est déjà en cache. Les textures de la démonstration sont dans `assets/` ; lancer
Cargo depuis la racine permet de les trouver.

## Documentation

- [Profiling GPU et collecte CPU/GPU](doc/profiling-gpu.md)
- [Guide de maintenance](doc/maintenance.md) : installation, carte du code,
  cycle d'exécution, invariants, procédures de modification, tests, diagnostic
  et préparation d'une livraison.
- [Documentation de l'API](doc/README.md) : guides détaillés et exemples compilés.
- [Distribution Windows et Linux](PACKAGING.md) : reconstruction des packages.

Les documents de `note/` et la
[proposition d'architecture Alpha](doc/architecture-mix-velum-prism-alpha.md)
contiennent des pistes de conception ; vérifier leur statut avant de les utiliser
comme spécification.

## Vérifier une modification

```powershell
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
cargo doc --locked -p velum --no-deps
```

Les tests GPU sont ignorés par défaut. Le guide de maintenance décrit comment
les exécuter et quels contrôles visuels compléter selon le changement.
