Lancer les tests unitaires et les cas `trybuild` avec :

```sh
cargo test -p velum --lib collections::memory --locked
```

Les cas `pass/` vérifient les conversions et la possibilité de nommer une
expression sans l'évaluer. Les cas `fail/` vérifient les dimensions, le scellement
des traits, les constructeurs privés, les dépassements, les ZST et la divisibilité.
Les appels génériques et les résultats ignorés sont également couverts.

Garder au moins un cas `pass/` dans la même suite : `trybuild` utilise alors une
compilation avec génération de code, nécessaire pour déclencher les blocs const
génériques lors d'appels hors d'un contexte const. `cargo check` seul ne suffit pas.

Les fixtures chargent les sources réelles sous leur hiérarchie `collections`,
sans rendre publics les modules de la bibliothèque. Aucune nouvelle dépendance
n'est nécessaire : `trybuild` est déjà présent.

Après une modification volontaire des diagnostics, les régénérer avec
`TRYBUILD=overwrite` devant la commande, puis relire les fichiers `.stderr`.
Les snapshots correspondent au compilateur et à la cible de génération ; les
tailles et alignements décrivent la cible Rust, pas le layout des buffers GPU.
