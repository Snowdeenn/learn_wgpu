# Pipelines, shaders et bindings

`RenderPipeline` possède son `PipelineDescriptor`, ses layouts validés, son
pipeline wgpu et son contexte GPU. `Material` conserve un clone du pipeline et
ses bindings d'apparence. Les buffers et plages de géométrie appartiennent à
`Geometry`. Ces ressources sont clonables et ne dépendent d'aucun registre.

## Construire un pipeline

La macro déduit le contexte GPU du shader et retourne un `RenderPipeline` :

```rust
let pipeline = velum::try_pipeline_context! {
    shader: shader,
    format: format,
    bindings: [],
    schema: schema,
    vertex_layouts: vec![Some(Vertex::layout().into())],
    depth_stencil: Some(velum::backend::depth::opaque_state()),
}?;

let material = velum::try_material! {
    context: pipeline.clone(),
    bindings: [camera_binding.clone(), texture_binding.clone()],
}?;
```

Les champs supplémentaires alimentent directement `PipelineDescriptor`.
`PipelineDescriptor::new(shader, format)` fournit `vs_main`, `fs_main`, aucun
blending, aucune profondeur et un échantillon. Les champs `vertex`, `fragment`,
`targets`, `primitive`, `multisample`, `label` et `schema` sont remplaçables.
Pour le blending, renseigner `targets` avec les `ColorTargetState` souhaités.
Les champs inconnus ou dupliqués sont rejetés par Rust.

Deux autres écritures construisent le même type :

```rust
let pipeline = velum::backend::pipeline::create_render(&context, description)?;
// Ou, en déduisant le contexte du shader :
let pipeline = velum::try_pipeline_context!(description)?;
```

`try_pipeline_context!` propage les erreurs ; `pipeline_context!` utilise `expect`.
Le constructeur explicite vérifie que les shaders appartiennent au device fourni.
Le pipeline conserve son contexte et ses ressources ; aucun `ContextId` ni
propriétaire de registre supplémentaire n'est nécessaire.

La description et le pipeline sont immuables, consultables par
`pipeline.description()` et `pipeline.as_raw()`. Pour modifier les états GPU,
créer un nouveau pipeline puis mettre à jour les matériaux concernés.

## Bindings communs et matériaux

Les bindings communs sont des `BindingSet`. Leur schéma,
leurs ressources, leur contexte GPU et les doublons sont vérifiés dès la création.
Ils peuvent ne remplir qu'une partie du schéma : les autres ressources viennent
du matériau, de la phase, de l'objet ou de son stream d'instances.

La préparation assemble les contributions communes de l’appel, du matériau,
de l’objet et du stream d’instances. Cet ordre ne donne aucune priorité
silencieuse : un doublon est une erreur. `BindingUse::overriding` demande une
substitution explicite. Les offsets dynamiques des defaults valent zéro ; une
contribution explicite peut les remplacer avec `with_offsets`.

## Dessin direct et phases

Les objets utilisent la même préparation pour le dessin direct et les phases :

```rust
velum::backend::object::draw(&object, &common_bindings, pass)?;
// Ou :
phase.push(object);
phase.execute(pass)?;
```

Une opération wgpu personnalisée peut aussi appeler :

```rust
velum::backend::pipeline::bind(&context, &bindings, pass)?;
// Lier la géométrie, puis émettre les commandes de dessin.
```

`bind` exige tous les bindings du schéma, vérifie les attachments déclarés et
conserve les allocations liées jusqu'à la clôture de la frame. Un groupe
partiellement rempli est une erreur. `bind_resolved` reste la primitive bas
niveau commune d'encodage ; elle n'effectue pas elle-même la validation et ne
dessine pas.

Pour les formats standards, utiliser `standard::mesh::create_pipeline(&context, format, blend, depth)`.
Le compute conserve ses types et macros dédiés.

## Binding de buffers vérifiable

```rust
use velum::backend::buffer;

let context = pollster::block_on(context::create(&adapter, &Default::default()))?;
let allocator = buffer::BufferAllocator::new(&context);
let camera = buffer::uniform::<[f32; 4]>(&allocator, 1)?;
let (layout, group) = velum::try_bind_group! {
    context: &context,
    wgpu::ShaderStages::VERTEX_FRAGMENT => camera
}?;
```

Cet exemple montre seulement un uniforme vec4 ; une caméra complète utilise une
matrice au layout correspondant au shader. Les ressources sont numérotées dans
l'ordre de déclaration. `try_bind_group!` et `try_bind_group_layout!` propagent
les erreurs de résolution. Les variantes sans `try_` utilisent `expect` et peuvent
paniquer si la ressource est invalide.

Les builders `BindGroupLayoutBuilder` et `BindGroupBuilder` offrent les mêmes
outils à un niveau plus explicite : textures, samplers, buffers et régions.
`Bindable` décrit le type et la ressource à fournir à wgpu.

## Bindings de cibles redimensionnables

`bindings::create(&context, group, entries)` crée un set propriétaire et clonable.
Les mêmes sets sont utilisés pour les matériaux, les objets et les effets.

```rust,ignore
let set = bindings::create(&context, 0, vec![
    (0, BindingResource::Target(source.clone())),
    (1, BindingResource::Sampler(sampler.as_raw().clone())),
])?;
pipeline::bind(&pipeline, &[set.clone().into()], pass)?;
```

Les références de targets sont résolues à chaque préparation, y compris après un
resize. `BindingResource::Target` conserve un clone propriétaire de la cible.
`set.replace_entries(entries)` publie une mise à jour visible par tous les clones
après validation. Les vues de textures et les régions de buffers sont directement
possédées par les sets.

## Shaders et samplers

`backend::load_shader(label, path)` charge le WGSL depuis le disque, avec un
chemin relatif au répertoire de travail ou absolu. Les shaders fournis par
Velum sont dans `velum/assets/shaders/` et intégrés à la compilation avec
`include_str!` : les matériaux standards et effets n'ont pas besoin de fichiers
WGSL dans le répertoire de travail de l'application.

`SamplerBuilder` configure les filtres et modes d'adressage. Les helpers
`sampler::filtering` et `sampler::pixel_art` donnent des réglages courants.
Un sampler filtrant doit être associé à une texture et un layout filtrables.

## Compute

`pipeline::compute` contient les pipelines autonomes et les outils de dispatch.
`create_compute(&context, description)` retourne un `ComputePipeline` clonable qui
conserve son contexte, ses layouts et son pipeline GPU, sans registre ni ID.
`dispatch(&pipeline, &bindings, [x, y, z], pass)` valide les ressources et les limites.
Les exports `pipeline::create_compute`, `pipeline::ComputePipeline` et
`pipeline::dispatch` restent disponibles.

Les helpers bruts `ComputePipelineBuilder`, `ComputePipelineContext` et
`define_compute_pipeline_context!` restent utilisables sans enregistrement global.
Le builder prend le contexte explicitement : `builder.build(&context)`.

Les autres builders GPU suivent la même convention : `build(&context)` pour
textures, samplers, layouts et pipelines graphiques ; `build(&context, &layout)`
pour un bind group. Les macros de bindings demandent `context: &context,`.
`standard::mesh::create_pipeline(&context, format, blend, depth)` et `standard::Cameras::new(&context, ...)`
utilisent la même connexion explicite.
