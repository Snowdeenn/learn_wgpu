# Géométries et matériaux décrits

Les modules `backend::geometry`, `backend::material` et `backend::object`
intègrent les descriptions de Prism au cycle d'image de Velum. Les scènes,
`RenderData`, les passes, le planning, les
effets, le texte et les propriétaires restent ceux de Velum. Les helpers de
dessin direct conservent leurs conventions de slots. Les pipelines graphiques
utilisent un `PipelineContext` unique, construit par `PipelineDescriptor` et
partagé par les matériaux. Les anciennes macros de templates et de contextes
typés sont remplacées par `try_pipeline_context!` / `pipeline_context!`.

L'intégration est indépendante du dépôt Prism. Alpha n'est pas modifié.

## Construire et exécuter

`cargo run -p velum --example offscreen --features standard -- /tmp/velum-offscreen.png` produit une image et
exécute trois frames : flou actif, relais sans flou, puis resize avec flou.
L'exemple associe particules, phases, caméra monde, HUD logique avec DPI,
texte et composition dans un même planning Velum. Il n'ouvre pas de fenêtre.

`cargo run --example custom_instances` montre des objets CPU applicatifs
avec un payload GPU de 32 octets et un binding au groupe 3, binding 7.

Les créations retournent `RenderResult<Material>` et `RenderResult<RenderPipeline>`.
Ces ressources se partagent avec `clone()` ; chaque objet conserve son matériau
et ses dépendances sans passer par un registre.

```rust
use velum::backend::{
    geometry::Geometry,
    material,
    object::RenderObject,
};

// Après initialisation du contexte GPU et création du contexte de pipeline :
let geometry = std::sync::Arc::new(Geometry::generated(0..3));
let material = material::create(pipeline.clone(), vec![])?;
let object = RenderObject::new(geometry.clone(), material.clone());
```

Les géométries comportent des vertex buffers à slots explicites, des régions,
un index buffer optionnel (`Uint16` ou `Uint32`), une plage et un `base_vertex`.
`Geometry::generated` représente les sommets produits par le shader.
`backend::geometry::from_mesh(&allocator, &mesh)` construit une géométrie avec
un `BufferAllocator` explicite et le format de vertex du mesh.
Les géométries ne passent plus par un registre : les objets partagent leur `Arc`,
qui conserve les allocations. `validate_for(&context)` vérifie la compatibilité
des buffers avec le device ; la préparation du dessin utilise le contexte du pipeline.

`Buffer::region()` et `BufferRegion::from_buffer(&buffer)` partagent le bail de l’allocation typée. `subregion` reçoit une
plage **relative à l'allocation**, vérifiée avant toute liaison. Le dessin
résout le slice borné, jamais le reste de la page. `BufferRegion::import`
accepte un buffer GPU dédié ; l'appelant garantit son device et ne doit pas
le détruire ni recycler sa mémoire pendant son utilisation.

`buffer::allocate_in` et `buffer::try_write_buffer` complètent les helpers
avec allocateur explicite et erreurs d’upload vérifiables. Les offsets
d'écriture sont en octets ; taille et offset doivent être multiples de quatre.
Les allocations typées conservent la taille maximale d'une page (1 Mio).

## Schémas, ressources et macros

`BindingEntry` est un `wgpu::BindGroupLayoutEntry`. Uniforms, storage, textures,
samplers, textures storage et arrays utilisent donc toutes les contraintes
wgpu, dont visibilité, dimension, accès, taille minimale et offset dynamique.
Les limites, features, layouts et compatibilité shader sont vérifiés par les
builders communs et les scopes d'erreur GPU. Les groupes absents restent absents.

```rust
use velum::backend::{bindings, BindingResource};
let schema = velum::binding_schema! {
    3 => [bindings::buffer_entry(
        7, wgpu::ShaderStages::VERTEX,
        wgpu::BufferBindingType::Storage { read_only: true }, 16, false,
    )],
};
let parameters = velum::try_binding_set! {
    context: &context,
    group: 0,
    entries: [5 => BindingResource::uniform(&buffer::BufferAllocator::new(&context), &[1.0_f32; 4])?],
}?;
```

`try_pipeline_context!` construit et enregistre un `PipelineContext` unique.
La forme `shader`, `format`, `bindings` accepte ensuite tous les champs de
`PipelineDescriptor`. Une autre forme accepte `description: descriptor,
bindings: [...]`, ou seulement le descriptor sans bindings communs.
Les variantes sans `try_` utilisent `expect`.

`material::create(pipeline, bindings)` conserve le pipeline et ses bindings.
`material::try_update(&mut material, pipeline, bindings)` valide le remplacement ;
les clones déjà détenus par les objets conservent le matériau précédent.
Le batching compare leur identité avec `same_material`.
Les bindings communs du contexte et ceux du matériau sont validés ensemble.
Les géométries et streams d'instances sont portés par les objets.
Voir [les contextes et macros](pipelines.md) pour la construction complète.

La liaison graphique reste centralisée dans `pipeline::bind_resolved` : pipeline,
groupes et offsets dynamiques, vertex buffers et slices bornés, index buffer.
Le dessin direct d'objets et les phases partagent la préparation et la validation.
`pipeline::bind` retourne maintenant `RenderResult` ; `bind_with` résout tous
les bindings d'une opération personnalisée.
`pipeline::try_compute` et `pipeline::dispatch` conservent leurs schémas explicites.

La résolution joint les bindings par défaut du contexte, les contributions communes de la phase, celles
du matériau, celles de l'objet, puis le stream d'instances. Deux contributions
au même `(groupe, binding)` produisent une erreur. Un objet peut demander une
substitution explicite avec `BindingUse::overriding(id)`. Aucune priorité
silencieuse ne masque un conflit.

Les offsets dynamiques de `BindingUse::with_offsets` suivent l'ordre croissant
des bindings dynamiques du set. `BindingResource::Buffer { region, size }`
sépare la taille liée de la capacité : `offset_dynamique + size` doit rester
dans la région. Même aligné, un offset qui déborde la sous-allocation est rejeté.

`BindingResource::Target` conserve un propriétaire de cible et résout sa vue
actuelle à chaque préparation. Le resize et la révision sont ainsi respectés.
`BindingResource::Texture` conserve directement une `texture::TextureView`,
qui garde sa texture et son contexte GPU en vie. `TextureArray` conserve une
liste de ces vues. L’assemblage vérifie le device des vues ; deux contextes
qui partagent le même device sont compatibles. Le sampler se fournit avec
`BindingResource::Sampler`.

Les textures conservent uniquement leur texture, leur vue et leur sampler ;
elles ne créent ni layout ni bind group. Les matériaux résolvent leurs binding
sets via le schéma du pipeline. Pour le dessin direct, `GroupSchema::try_resolve`
assemble un `BindingSet` non enregistré et retourne un groupe qui conserve ses
ressources. Les helpers de sprites utilisent ce même chemin au groupe 2.

## Instances applicatives, formes, sprites et particules

Un payload applicatif peut implémenter le marqueur historique `Instance` et le
nouveau `GpuInstance`, qui exige `Pod + Send + Sync` et décrit sa liaison :

```rust
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Color([f32; 4]);
impl velum::backend::instances::Instance for Color {}
impl velum::backend::GpuInstance for Color {
    fn binding() -> velum::backend::InstanceBinding {
        velum::backend::InstanceBinding::Storage { group: 3, binding: 7 }
    }
}
```

`instances::upload(&allocator, &values, Color::binding())` transfère ce format sans conversion en un format universel.
La variante `Vertex` décrit le slot, le stride, le step mode et les locations.
Le contexte de pipeline doit porter exactement le même layout. Les plages d'instances sont
vérifiées contre la capacité du stream. Comme en wgpu, les offsets des attributs
et les layouts storage doivent correspondre à la représentation WGSL ; `Pod`
garantit la validité des copies mémoire, pas la sémantique des champs du shader.

Pour séparer métadonnées CPU et payload GPU, implémenter `InstanceSource`
(`type Gpu`, `gpu_data`, `binding`) puis `ObjectInstance` (`geometry`,
`material`, `sort_key`). `instances::submit` extrait les données et crée les
objets, en découpant les uploads selon la capacité des pages.

Sous la feature `standard` (désactivée par défaut), les modules `velum::standard::{mesh,
sprite, sprite_array}` exposent chacun `create_pipeline(&context, format, blend, depth)`,
leur shader statique et leur payload spécialisé. `Slots` publie des constantes fixes,
cohérentes avec le WGSL : instances `(0, 0)`, caméra `(1, 0)`, texture `(2, 0)`,
sampler `(2, 1)` et vertex buffer `0`. Aucun remplacement textuel des shaders n'a lieu.

`standard::sprite::create_material(pipeline, texture_asset)` utilise le device du
pipeline et retient les ressources par les bindings ordinaires. Les textures
2D/atlas et tableaux sont vérifiés contre la dimension déclarée par le pipeline.

`instances::submit`, `instances::submit_with` et `backend::sprite::submit_sprites`
produisent tous des `RenderObject` via la même préparation générique.

Les sorties de particules exposent `output.instances::<T>()` pour visiter
les données typées après préparation, et `output.submit(&mut phase)` pour les
soumettre. Chaque `ParticleRenderInstance<T>` conserve son `RenderObject`.
`RenderGeometry`, `RenderAnimatedSprite` et `RenderTrail` reçoivent un
objet et une fonction `encode(ParticleSample) -> T` : l'application choisit le
format GPU et ses bindings en accord avec le matériau.
`velum::geometry::Tesselator` ajoute les formes CPU de Prism, dont le nine-patch,
directement au format de sommets Velum.

## Phases, passes et erreurs

`object::RenderPhase` garde les politiques Velum : soumission, ordre explicite,
profondeur croissante ou décroissante. Les tris sont stables. Après tri, seules
les plages d'instances voisines, contiguës et de mêmes géométrie, matériau,
stream et bindings sont fusionnées. Les commandes de la phase sont consommées
même en cas d'erreur ; les capacités des vecteurs sont réutilisées.

`object::prepare` est commun au dessin direct et au dessin par phases.
`object::PhaseOperation` récupère une phase par `RenderDataId` et s'insère dans
`RenderSequence` ou toute passe du planning. Les effets historiques opèrent
sur les cibles rendues par les objets, avec leurs connexions, activation et relais.

La politique choisie est la **propagation** : diagnostic contextualisé puis
`RenderError`, converti en `PassError`. Aucun dessin invalide n'est ignoré et
aucun matériau de secours n'est substitué. Après une erreur d'exécution,
abandonner l'encodeur entier. Une phase valide ses objets avant de les encoder.
Les remplacements valident une nouvelle description avant de remplacer l'entrée.

Les passes Velum vérifient formats couleur/profondeur et multisampling des
contextes de pipeline. Une intégration avec une passe wgpu externe peut déclarer ses
attachments avec `pipeline::AttachmentScope` pour obtenir le même contrôle.
Le blending est validé lors de la construction du pipeline. Le comportement
historique de profondeur par passe (clear à 1) est conservé.

## Cycle d'image, caméras et rapport

`Renderer::begin_frame` et `renderer::OffscreenFrame::new` commencent le rapport.
Créer la frame avant de préparer les ressources à mesurer. Ils conservent les
allocations encodées jusqu'à la soumission ou l'abandon, afin qu'une passe
ultérieure ne réutilise pas leur mémoire. `finish` soumet ; le drop abandonne
l'encodeur puis libère les allocations temporaires, le cache d'instances et le texte.
Une seule image peut être en préparation sur le thread de rendu.

Avec un encodeur brut, commencer par `report::begin`, puis après soumission
appeler `backend::submitted`, `text::submitted` et `report::submitted(&context)`. Sur abandon,
détruire d'abord tous les encodeurs et command buffers, puis appeler
`backend::discard`, `text::discard`, `report::abandoned(&context)`. Ne jamais soumettre ensuite
les anciennes commandes. Le cache historique d'instances reste géré par le
cycle `Frame` pour les consommateurs de l'ancienne API.

`standard::Cameras` propose deux bindings à un emplacement choisi. La caméra
monde utilise `Camera2D`; la caméra écran emploie les pixels logiques, origine
en haut à gauche, avec la même conversion DPI que `TextSpace::Screen`.
Le client conserve le suivi, la secousse, le zoom et les entrées.

`report::snapshot` rassemble :

| Mesure | Périmètre |
| --- | --- |
| Passes | Passes réellement ouvertes par les builders/listes Velum, activation respectée. |
| Draws, batches, instances | Formes, sprites, objets de rendu et fullscreen intégrés. |
| Dispatchs | `pipeline::dispatch`. |
| Uploads | Écritures non vides de buffers, écritures de textures par couche et uploads d'instances. Les octets déclarés sans catégorie sont séparés. |
| Allocations | Nouvelles allocations utilisées par les uploads d'instances réussis pendant la période du contexte. |
| Buffers | Allocations actives, octets logiques et capacité des pages de l’allocateur explicitement interrogé. |
| Texte | Invocations Glyphon réussies ; ses draws et uploads internes restent opaques. |
| Diagnostics | Préparations, erreurs de dessins, de passes et d'effets instrumentées. |

`snapshot_with_allocator(&allocator)` ajoute les statistiques de cet allocateur.
Avec `profiling-cpu`, les profils de frame détaillent les scopes `pass.execute`,
`phase.prepare`, `phase.encode`, `queue.submit` et `surface.present`.
`snapshot` laisse `buffers` à `None`. Les compteurs se lisent dans
`FrameReport::statistics`. `render.drawn_instances` compte les instances
encodées par les draws, tandis que `uploads.uploaded_instances` compte celles
transférées. `uploads.total_bytes()` additionne les catégories, avec les octets
d'instances comptés uniquement dans `instance_bytes`.
Les compteurs de commandes appartiennent au thread de rendu. Les mesures de
capacité ne désignent jamais la mémoire physique GPU. Les commandes encodées
d'une image abandonnée restent comptées ; `FrameOutcome` distingue cet abandon.
Les opérations personnalisées contribuent avec `report::record_external` ou,
pour déclarer des transferts classés, `report::record_buffer_write`,
`report::record_texture_write` et `report::record_instance_upload`.
Ces fonctions prennent désormais `&Context` en premier argument. Déclarer uniquement les opérations effectuées hors des helpers Velum.
Ces compteurs sont actifs dans toutes les configurations de features.

Les constructeurs GPU utilisent un `&Context` explicite. Les pipelines et bindings
conservent leurs ressources et leur connexion GPU. Les imports GPU bruts doivent
provenir du device déclaré. Les API historiques non migrées restent distinctes.

Les pipelines sont immuables et les bindings vers les cibles suivent leur révision.
Le dernier propriétaire libère les ressources ; les objets préparés et les
allocations encodées conservent leurs dépendances jusqu'à la clôture de l'image.
Aucun cache supplémentaire de layout, pipeline ou bind group, aucune vue ou
file d'uploads différés `FrameV2`, aucun rechargement automatique de shaders,
ni chaîne bloom/HDR/tone mapping ne sont ajoutés.

## Vérification

```sh
cargo test --offline --all-targets
cargo test --offline --doc
cargo test --offline --lib -- --ignored
cargo test --offline --test material_gpu -- --ignored
cargo run --offline -p velum --example offscreen --features standard -- /tmp/velum-offscreen.png
cargo run --offline --example custom_instances
```

La suite lit les pixels pour vérifier les instances applicatives, les slots
déplacés, les vertex buffers et indices sous-alloués, les indices 16 bits,
l'ordre alpha stable, le batching, les sprites/arrays/atlas, le resize et les
propriétaires de scènes. Elle vérifie aussi les offsets dynamiques, les mises
à jour invalides, les allocations gardées entre passes et l'abandon de frame.
