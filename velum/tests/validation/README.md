Les tests unitaires et les cas `trybuild` de la couche validation se lancent avec :

```sh
cargo test -p velum --lib collections::validation --locked
```

Les fichiers `fail/*.stderr` contiennent les diagnostics attendus. Pour les
régénérer après une modification volontaire, utiliser `TRYBUILD=overwrite` avec
la même commande, puis vérifier les diagnostics produits.

Conserver le cas `pass/` dans la même suite : il force `trybuild` à générer du
code, ce qui vérifie aussi le rejet de `Proof::verify()` appelé hors d'un
contexte `const` lorsque la proposition est fausse.

`support.rs` charge les sources réelles des modules privés sans changer la
visibilité de l'API. Les tests ne nécessitent pas de GPU.
