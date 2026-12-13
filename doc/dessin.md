# Formes, sprites, commandes et phases

## Formats acceptés

Le backend peut dessiner les types de l'application qui implémentent ses traits :

- `Instance` : marqueur de données d'instance CPU.
- `ShapeInstance` : fournit un mesh enregistré, un RenderInstance et une clé de tri.
- `SpriteInstance` : fournit un Sprite, sa représentation RenderInstance et une clé.
- `TextInstance` : chemin dédié au texte, décrit dans le guide suivant.

`InstanceData<T>` est un Vec typé avec des accès Deref. `InstanceStorage` est un
stockage local de groupes identifiés, distinct des arènes globales de ressources.
Avec RenderData, on peut également stocker directement plusieurs InstanceData.

## RenderInstance

Le format GPU standard contient couleur RGBA, position 2D, échelle, rotation en
radians, profondeur, couche de texture et UV. Le champ `layer` est un indice de
texture array : ce n'est pas un ordre de scène. Le padding fait partie du layout.
Ne pas changer cette structure sans adapter les shaders correspondants.

Les traits permettent de produire ce format depuis des objets applicatifs sans
exposer leur représentation métier au backend. `sort_key()` utilise par défaut
un ordre explicite 0 et la profondeur de RenderInstance ; le surcharger évite
une conversion complète supplémentaire quand on connaît déjà la clé.

## Géométrie

`geometry::mesh::Mesh` permet d'ajouter vertices et indices. Les helpers
`create_rect_vertices`, `create_triangle_vertices`, `create_circle_vertices`
produisent des meshes CPU. `shape::register(None, mesh)` les enregistre au GPU et
retourne un propriétaire. Le mesh expose ensuite un ID aux instances.

`shape::Shape` est un type de forme prêt à employer. Ses conversions de profondeur
actuelles sont orientées 2D ; pour des règles spécifiques, implémenter le trait
sur son propre type. Le pipeline doit accepter le layout des vertices du mesh.

## Sprites et textures

`Sprite::Separate` utilise une texture indépendante ; `Array` désigne une couche ;
`Atlas` référence une région ; `Animated` conserve une plage de couches et son état
d'animation. `sprite::run_animated` actualise cet état sur un InstanceData mutable.
La cadence est actuellement déduite de la plage, pas d'une piste d'animation
générale avec timings individuels.

`texture::load(&context, chemin)` charge une texture propriétaire ;
`sprite_texture(texture)` construit la ressource partagée utilisée par les sprites.
`load_array` et `sprite_array` traitent les arrays ; `load_atlas` et `sprite_atlas`
traitent les atlas. Une région obtenue par `atlas_region` conserve directement
son atlas. Les sprites et les modules de particules conservent leurs ressources
par clonage, sans identifiant ni registre global de textures.

Le chargement accepte `Mipmaps::None` et `Mipmaps::Levels(1)` ; les demandes de
plusieurs niveaux renvoient `TextureError::UnsupportedMipmaps` avant allocation.
Ce chargement n’est pas un cache par chemin : l’application peut conserver un
cache de `Texture` ou de `TextureAsset` si elle souhaite cette déduplication.

## Dessin direct

Après avoir lié un pipeline compatible dans une opération :

```rust
velum::backend::shape::draw_all(&mut objects, pass)?;
velum::backend::sprite::draw_all(&mut sprites, pass)?;
```

Ces fonctions dessinent dans l'ordre fourni. Les batchers regroupent uniquement
les voisins compatibles. `batch` crée un Vec de batches ; `batch_into` remplit
un Vec réutilisable. `draw` exécute un batch donné. Les gros groupes sont découpés
pour respecter les allocations du cache.

Le chemin sprite attend la convention actuelle : groupe 0 instances, groupe 1
typiquement caméra, groupe 2 texture/sampler, plus la géométrie et les indices
appropriés dans le contexte de pipeline. Le backend ne déduit pas les shaders.

## Rendu par objets et phases

Une phase contient des `RenderObject` : géométrie, matériau, stream et plage
d'instances, bindings et clé de tri. Le chemin historique `DrawCommand` est supprimé.

```rust
use velum::backend::{RenderPhase, RenderObject, PhaseId, SortPolicy};
let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::BackToFront);
let mut object = RenderObject::new(geometry.clone(), material_id);
object.phase = phase.id;
phase.push(object);
phase.execute(pass)?;
```

Renseigner `object.phase` ne soumet pas l'objet : appeler `phase.push`.
L'identifiant de phase vérifie la catégorie, sans routage automatique.
`standard::submit_shapes`, `standard::submit_sprites` et `instances::submit`
créent et soumettent les objets à partir des instances applicatives.

Les chemins `backend::RenderPhase`, `backend::phase::RenderPhase` et
`backend::object::RenderPhase` désignent le même type.
Pour raccorder une phase stockée dans `RenderData` à une passe, utiliser
`PhaseOperation { phase: phase_handle }`. Voir [les matériaux](materials.md).

## Tri et batching

- PreserveOrder : ordre de soumission.
- DrawOrder : DrawSortKey.draw_order croissant.
- FrontToBack : profondeur croissante, proche d'abord.
- BackToFront : profondeur décroissante, loin d'abord.

Les tris sont stables et les profondeurs doivent être finies. Le tri ne modifie
pas les objets sources. Les dessins voisins ne fusionnent que si la géométrie,
le matériau, le stream et les bindings correspondent et si les plages
d'instances sont contiguës. Aucun regroupement ne change l'ordre visuel.

`objects()` consulte les soumissions ; `clear()` les abandonne. `execute()`
trie, valide, dessine puis vide la phase, même en cas d'erreur, en conservant
les capacités des vecteurs. Soumettre les objets à chaque image.

La phase ne configure ni blending, ni profondeur, ni attachments : ces états
appartiennent aux matériaux et passes. Le tri 3D dépendant de la vue reste
à fournir par l'application.
