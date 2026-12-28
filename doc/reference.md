# Index de l'API publique

Cet index sert de carte des fonctionnalités. Pour les signatures complètes et les
champs de tous les builders, exécuter `cargo doc --offline --no-deps` et ouvrir
`target/doc/velum/index.html`. Un symbole accessible n'est pas nécessairement un
engagement de stabilité définitif ; les restrictions importantes sont signalées
dans les guides.

## Façade et scènes

- `Velum` : new/default, add_scene, scene/scene_mut, activate, active_scene,
  deactivate, remove_scene, render.
- `Scene`, `SceneId`, `SceneError` : conteneur, identité et erreurs de sélection.
- `SceneRenderer`, `SceneRendererBuilder`, `scene_renderer::renderer` : construction.
- `add_pass`, `activate_pass`, `deactivate_pass` : passes locales.
- `add_effect`, `effect`, `effect_mut`, `remove_effect`, `set_effect_active` : effets.
- `append_effect`, `insert_before`, `insert_after`, `schedule` : planning.
- `connect`, `resolve_source`, `validate`, `prepare_effects`, `execute` : raccords et rendu.
- `EffectId`, `EffectSource`, `ScheduleAnchor`, `ScheduleError` sont réexportés à
  la racine ; `PassId` et `ScheduledPass` sont dans `api::scene_renderer`.

## Données et propriété

- `RenderData`, `RenderDataId<T>`, `RenderDataError` : insert, get/get_mut,
  require/require_mut, remove.
- `OwnedResource`, `SharedResource`, `ResourceHandle` : new, id, share, clone, Drop.
- `core::Resources` : insert, read_resource, write_resource, stockage par type.
- `core::Input` et `unique_resource!` : utilitaires d'application existants.
- `backend::instances::{Instance, InstanceData, InstanceStorage, InstanceId,
  InstanceUploader, PreparedInstances}` : groupes d’instances et préparation GPU.
- `backend::frame_data::FrameData` reste un ancien conteneur public ; le chemin
  actuel des opérations utilise RenderData. Ne pas bâtir une nouvelle intégration
  sur cet ancien type uniquement parce qu'il est encore accessible.

## Backend GPU

- `context::{Context, InitError, init, create, from_raw}` : connexions GPU explicites.
  `Context::device`, `queue`, `same_device` donnent accès aux handles et à leur compatibilité.
- `renderer::{Renderer, RendererInitError, Frame}` : new, resize, begin_frame ;
  execute, size_in_pixels, render_parts, finish. render est déprécié.
- `buffer::{Buffer, BufferAllocator, BufferRegion, BufferKind, BindableBufferKind, AllocError,
  BindingError, uniform, storage, storage_rw, storage_vertex, vertex, index,
  write_buffer, delete_buffer}`.
- `bind_group::{Bindable, BindGroupLayoutBuilder, BindGroupBuilder}` et macros
  `try_bind_group!`, `try_bind_group_layout!`, `bind_group!`, `bind_group_layout!` (argument explicite `context: &context`).
- `sampler::{Sampler, SamplerBuilder, filtering, pixel_art}`.
- `load_shader` : chargement WGSL depuis un fichier.

## Cibles et ressources de dessin

- `target::{RenderTarget, WeakRenderTarget, RenderTargetDescriptor, TargetSize,
  PassTarget, create_target, resize}`.
  create_target produit un handle autonome clonable ; resize remplace sa texture.
- `depth::{DepthTarget, FORMAT, opaque_state, depth_from_ground_y}`.
- `bindings::{BindingSet, BindingResource, BindingUse, create, resolve_group}`.
  Les sets poss�dent leur contexte et leurs ressources ; leurs clones partagent
  les mises � jour via `replace_entries`, sans registre global.
- `texture::{Texture, TextureView, TextureArray, TextureAtlas, AtlasRegionHandle,
  TextureAsset, TextureBuilder, LoadOptions, Mipmaps, ColorSpace, create, view,
  load, load_with, load_array, load_array_with, load_atlas, load_atlas_with,
  atlas, atlas_region, sprite_texture, sprite_array, sprite_atlas}`.
  Ces ressources sont propriétaires et partageables par `clone`, sans registre global.
  Le chargement refuse les chaînes de plusieurs mipmaps avec `UnsupportedMipmaps`.
- `sprite::{Sprite, SpriteInstance, Batch, batch, batch_into,
  prepare_sprites, prepare_sprite_batch, prepare_sprite_batches,
  submit_sprites, submit_sprite_batch, submit_sprite_batches, run_animated}`.
- `geometry::{Mesh, Vertex}` et les fonctions de primitives réexportées dans
  `geometry` (les sous-modules d’implémentation sont privés).

## Passes, pipelines et phases

- `pass::{PassContext, PassList, PassError, render, compute, execute, execute_one,
  RenderOperation, ComputeOperation, RenderSequence, RenderPassBuilder}` ainsi
  que les builders d'attachments réexportés.
- Macros `define_render_operation!` et `define_compute_operation!`.
- `pipeline::{RenderPipeline, PipelineDescriptor, RenderPipelineBuilder,
  create_render, bind, bind_resolved}` et `try_pipeline_context!`, `pipeline_context!`.
- `pipeline::compute::{ComputePipelineBuilder, ComputePipelineContext,
  ComputePipeline, ComputePipelineDescriptor, create_compute, dispatch, bind}` et macros compute associées.
- `phase::{PhaseId, PhaseOperation, RenderPhase}` et
  `sort::{DrawSortKey, SortPolicy}`, également réexportés dans backend.
- `report::{FrameReport, FrameOutcome, begin, snapshot, snapshot_with_allocator, record_external}`.
  Les compteurs de `FrameReport::statistics` utilisent les types
  `profiling::statistics::{FrameStatistics, RenderStatistics, UploadStatistics}`.
- `create_marker!` déclare des types marqueurs sans état.

## Effets et utilitaires de rendu

- `effects::{RenderEffect, EffectError, EffectInputDesc, EffectInputKind}`.
- `effects::effect::EffectAny` : support de l'accès typé.
- `blur::{BlurEffect, BlurSettings, BlurParams, MAX_BLUR_RADIUS}` et opérations
  horizontal/vertical ; utiliser normalement la PassList possédée par l'effet.
- `composite::{CompositeEffect, CompositionOperation}` : composition et set_source.
- `present::{PresentEffect, PresentOperation}` : présentation de texture.
- Modules `bloom` et `hdr` : emplacements de développement, pas encore des effets
  complets raccordables disponibles.

## Texte, caméra et particules

- `text::{TextDescription, TextLayout, TextResource, Text, TextInstance,
  TextPlacement, TextSpace, TextClip, TextView, TextBatch, TextError, TextSystem}`.
- `text::{create, set_text, set_layout, create_batch, prepare, draw,
  submitted, discard}` ; styles de police réexportés selon `text/mod.rs`.
- `camera::{Camera2D, Camera2DController}`.
- `particle::{EffectDescription, EffectInstance, EmitterSettings, ParticleEffect,
  ParticleSystem, create_effect, pause_effect, resume_effect, move_effect,
  effect_state, update_effect, prepare_effect, with_prepared_effect,
  register_effect, unregister_effect, spawn_effect, update_effects, prepare_effects,
  for_each_prepared_effect}`.
- `particle::modules` contient les modules d'initialisation, simulation et rendu,
  les traits correspondants et les sorties préparées. Voir le [guide des particules](particules.md) pour les
  limites actuelles d'extension depuis une autre crate.

Les guides couvrent les usages et leurs responsabilités ; la référence générée
permet de vérifier chaque option de builder avant d'écrire un shader ou un layout.
Voir le [guide du Render Graph](../velum/src/backend/graph/README.md).
