# Contextes de pipelines, shaders et bindings

`PipelineContext` est la ressource graphique unique de Velum. Il conserve son
`PipelineDescriptor`, ses layouts validés, son pipeline wgpu et les propriétaires
de ses bindings communs. `Material` référence ce contexte et ajoute ses ressources
d'apparence. Les buffers et plages de géométrie appartiennent à `Geometry`.

## Construire un contexte

La macro construit et enregistre le contexte ; elle retourne un propriétaire :

```rust
let context = velum::try_pipeline_context! {
    shader: shader,
    format: format,
    bindings: [camera_binding.clone()],
    schema: schema,
    vertex_layouts: vec![Some(Vertex::layout().into())],
    depth_stencil: Some(velum::backend::depth::opaque_state()),
}?.share();

let material = velum::try_material! {
    context: context.clone(),
    bindings: [texture_binding.clone()],
}?;
```

Les champs supplémentaires alimentent directement `PipelineDescriptor`. Le
constructeur `PipelineDescriptor::new(shader, format)` fournit `vs_main`,
`fs_main`, aucun blending, aucune profondeur, un échantillon et aucun binding
ou vertex layout. Les champs `vertex`, `fragment`, `targets`, `primitive`,
`multisample`, `label` et `gpu_context` restent explicitement remplaçables.
Pour le blending, renseigner `targets` avec les `ColorTargetState` souhaités.
Les champs inconnus ou dupliqués sont rejetés par Rust.

Deux autres écritures utilisent exactement la même construction :

```rust
let owner = velum::backend::pipeline::try_register(description, bindings)?;
let owner = velum::try_pipeline_context! {
    description: description,
    bindings: [camera_binding],
}?;
// Sans bindings communs :
let owner = velum::try_pipeline_context!(description)?;
```

`try_pipeline_context!` propage les erreurs ; `pipeline_context!` utilise `expect`.
Les valeurs du schéma et des bindings ne sont évaluées qu'une fois.
`gpu_context: Some(id)` sélectionne un device enregistré ; `None` est le device
par défaut. Garder le propriétaire du device pendant l'utilisation des ressources.

La description et le pipeline enregistré sont immuables et consultables par
`pipeline::get(id)?.description()` et `.pipeline()`. Pour modifier les états
GPU, créer un nouveau contexte puis mettre à jour les matériaux concernés.
`pipeline::get` retourne un snapshot partagé, sans conserver le verrou du registre.

## Bindings communs et matériaux

Les bindings communs sont des `BindingSet`. Leur schéma,
leurs ressources, leur contexte GPU et les doublons sont vérifiés dès la création.
Ils peuvent ne remplir qu'une partie du schéma : les autres ressources viennent
du matériau, de la phase, de l'objet ou de son stream d'instances.

La préparation assemble dans l'ordre : contexte, contributions communes de
l'appel, matériau, objet, stream d'instances. Cet ordre ne donne aucune priorité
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
velum::backend::pipeline::bind_with(&context, &bindings, pass)?;
// Lier la géométrie, puis émettre les commandes de dessin.
```

`bind_with` exige tous les bindings du schéma. `bind` lie seulement le pipeline
et ses groupes communs fournis ; les groupes absents sont laissés à l'opération.
Un groupe partiellement rempli est une erreur : le compléter avec `bind_with`.
Ces fonctions renvoient `RenderResult`, vérifient les attachments déclarés et
conservent les allocations liées jusqu'à la clôture de la frame.
`bind_resolved` reste le primitive bas niveau commun d'encodage. Il n'effectue
pas lui-même la validation et ne dessine pas.

Le type `PipelineId` graphique n'est plus générique. Il n'y a plus de
`MaterialTemplate`, `MaterialPipelineContext`, `DrawPipeline`, ni de macro
`define_pipeline_context!`. Pour les formats standards, utiliser
`standard::try_context`. Le compute conserve ses types et macros dédiés.

## Binding de buffers vérifiable

```rust
use velum::backend::buffer;

let allocator = buffer::BufferAllocator::new(&context::context(None));
let camera = buffer::uniform::<[f32; 4]>(&allocator, 1)?;
let (layout, group) = velum::try_bind_group! {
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

`bindings::create(&context, group, entries)` cr�e un set propri�taire et clonable.
Les m�mes sets sont utilis�s pour les mat�riaux, les objets et les effets.

```rust,ignore
let set = bindings::create(&context, 0, vec![
    (0, BindingResource::TargetReference(source_id)),
    (1, BindingResource::Sampler(sampler.as_raw().clone())),
])?;
pipeline::bind_with(&pipeline, &[set.clone().into()], pass)?;
```

Les r�f�rences de targets sont r�solues � chaque pr�paration, y compris apr�s un
resize. Leur propri�taire reste � conserver c�t� appelant ; `BindingResource::Target`
accepte aussi un propri�taire partag�. `set.replace_entries(entries)` publie une
mise � jour visible par tous les clones apr�s validation. Les vues de textures et
les r�gions de buffers sont directement poss�d�es par les sets.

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

`ComputePipelineBuilder`, `ComputePipelineContext`, `ComputePipelineId` et
`define_compute_pipeline_context!` constituent le chemin compute. Enregistrer le
contexte retourne également un propriétaire. Une ComputeOperation lie ce contexte
et lance le dispatch dans la passe fournie. Les dépendances de buffers arbitraires
ne sont pas analysées automatiquement par le graphe des effets de textures.
