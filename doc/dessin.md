# Formes, sprites, commandes et phases

## Formats acceptés

Le backend peut dessiner les types de l'application qui implémentent ses traits :

- `Instance` : marqueur de données d'instance CPU.
- `InstanceSource` : fournit les données GPU et leur mode de binding.
- `ObjectInstance` : ajoute une géométrie propriétaire, un matériau et une clé de tri.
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

Les traits permettent de produire des données GPU depuis des objets applicatifs.
`ObjectInstance::sort_key()` vaut `DrawSortKey::default()` ; l'application peut
fournir son ordre et sa profondeur. Les sprites standards utilisent leur clé dédiée.

## Géométrie

Les helpers CPU `create_rect_vertices`, `create_triangle_vertices` et
`create_circle_vertices` produisent des meshes. L'upload utilise un allocateur explicite :

```rust
let geometry = std::sync::Arc::new(
    backend::geometry::from_mesh(&allocator, &mesh)?
);
```

La géométrie possède ses allocations et décrit les slots de vertex buffers,
l'index buffer éventuel, la plage `elements` et `base_vertex`. Les objets et modules
de particules conservent leurs propres clones de l'`Arc<Geometry>`. Aucun ID de mesh
ni registre de formes n'est nécessaire. Les formes CPU restent disponibles dans
`velum::geometry` pour générer les sommets.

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

## Soumission commune

`instances::submit(&mut uploader, &objects, &mut phase)` accepte des `ObjectInstance`.
Quand géométrie ou matériau sont choisis au rendu plutôt que stockés dans les
instances, utiliser `instances::submit_with` avec un callback créant un `RenderObject` :

```rust
instances::submit_with(&mut uploader, &instances, &mut phase, |instance| {
    Ok(RenderObject::new(instance.geometry.clone(), material.clone()))
})?;
```

Quand toutes les instances partagent le même objet de référence :

```rust
let object = RenderObject::new(geometry, material);
instances::submit_batch(&mut uploader, &cubes, object, &mut phase)?;
```

`prepare_batch` retourne un `PreparedInstances` à transmettre plus tard à
`submit_prepared`. Ces helpers produisent un objet par chunk, avec une plage
`0..stream.count()`. Les chunks respectent la capacité du scratch et la taille
maximale d’une page GPU. Ils conservent la géométrie, le matériau, les bindings
additionnels et la clé de tri de l’objet fourni ; le stream et sa plage sont
remplacés. Pour trier les instances individuellement, utiliser `prepare_with`
ou `submit_with`.

Le callback peut renseigner la clé de tri et les bindings additionnels.
L’uploader conserve un allocateur et un scratch buffer réutilisable. Le contexte
d’upload est celui de son allocateur ; les matériaux doivent utiliser le même device. Les métadonnées CPU restent séparées
du payload GPU et une erreur de description n'ajoute aucun objet partiel à la phase.
`standard::submit_sprites` adapte les UV, couches et textures avant d'utiliser ce
même chemin. L'ancien dessin direct de sprites reste une API historique séparée.

## Rendu par objets et phases

Une phase contient des `RenderObject` : géométrie, matériau, stream et plage
d'instances, bindings et clé de tri. Le chemin historique `DrawCommand` est supprimé.

```rust
use velum::backend::{RenderPhase, RenderObject, PhaseId, SortPolicy};
let mut phase = RenderPhase::new(PhaseId::OPAQUE, SortPolicy::BackToFront);
let mut object = RenderObject::new(geometry.clone(), material);
object.phase = phase.id;
phase.push(object);
phase.execute(pass)?;
```

Renseigner `object.phase` ne soumet pas l'objet : appeler `phase.push`.
L'identifiant de phase vérifie la catégorie, sans routage automatique.
`instances::submit`, `instances::submit_with` et `standard::submit_sprites`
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
