# Compatibilité des pipelines — wgpu 30.0.1

Les prévalidations de Velum suivent le code de wgpu-core utilisé par Cargo.lock,
notamment `validation.rs` (`Interface::check_stage`, `NumericType::is_subtype_of`,
`check_texture_format`) et `device/resource.rs` (`create_render_pipeline`).
Source versionnée : https://docs.rs/crate/wgpu-core/30.0.1/source/src/validation.rs

- Attributs vertex : le genre scalaire doit correspondre (float, sint ou uint).
  Le nombre de composantes peut différer : le pilote fournit les valeurs par défaut.
  Les formats normalisés deviennent des flottants.
- Vertex vers fragment : l'entrée fragment peut être un sous-type numérique de
  la sortie vertex (même genre, largeur et nombre de composantes inférieurs ou
  égaux). Un scalaire en entrée peut recevoir une sortie vectorielle ; l'inverse
  échoue. Chaque entrée utilisateur doit avoir une sortie à sa location.
  Interpolation et sampling doivent correspondre dans l'IR Naga.
- Cibles couleur : le type numérique du format doit être un sous-type de la
  sortie fragment. Ainsi `vec2f` ne couvre pas `Rgba8Unorm`, tandis que `vec4f`
  couvre `R32Float`. Les sorties sans cible sont ignorées ; une cible sans sortie
  est acceptée par wgpu, même avec un masque d'écriture non vide.
- Les limites et alignements des layouts vertex restent applicables, y compris
  avec un stride nul. Les locations dupliquées sont interdites.

Ces prévalidations ne remplacent pas la validation wgpu : les fonctionnalités du
périphérique, les formats rendables, le blending et les autres états du pipeline
restent contrôlés par la création effective du pipeline.

## Exécution

CPU, avec le périphérique noop (aucun adaptateur requis) :

```sh
cargo test -p velum --lib
```

Comparaison GPU sans fenêtre :

```sh
cargo test -p velum --lib gpu_pipeline_compatibility -- --ignored --nocapture
```

La suite GPU compare les mêmes cas positifs et négatifs avec la création directe
wgpu (error scopes), puis avec `create_render` de Velum. Elle échoue explicitement
si aucun adaptateur n'est disponible ; elle est ignorée dans la suite par défaut.
Elle vérifie la création des pipelines, pas les pixels produits par un rendu.
