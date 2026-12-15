# Ressources GPU et données CPU

## Accès depuis une application

`velum::registries` expose les registres globaux : `context`,
`texture`, `shape`, `pipeline`, `compute`, `target`, `binding_set`, `text`
et `particle`. Ce sont les mêmes modules et les mêmes stockages que ceux
utilisés par le backend, partagés entre les scènes et les instances de `Velum`.

```rust
use velum::registries::{context, target, texture};

// Après context::init_with_adapter(&adapter) :
let owner = target::register(None, descriptor);
let snapshot = target::get(owner.id()).unwrap();
// Conserver owner dans l'application ou dans les données d'une scène.
```

Les ressources GPU nécessitent l'initialisation du contexte par défaut avec
`context::init_with_adapter(&adapter)`. L'application peut ensuite enregistrer ses ressources
et transmettre leurs IDs aux commandes de rendu de Velum.

## Handle, propriétaire, instantané

Un handle copiable (`RenderTargetId`, `PipelineId`, etc.) est un accès logique.
`OwnedResource<H>` en est le propriétaire exclusif, non clonable. Son `Drop`
appelle `ResourceHandle::release` pour retirer la ressource du stockage global.

```rust
let owner = target::register(None, descriptor);
let id = owner.id();
data.insert(owner); // La scène conserve la propriété.
```

Ne pas écrire `let id = target::register(None, descriptor).id();` : le propriétaire
temporaire est détruit à la fin de l'instruction et l'ID devient invalide.
Ne pas recréer plusieurs `OwnedResource::new(id)` sur des copies du même ID :
le constructeur ne garantit pas l'unicité à ta place.

Pour partager la propriété :

```rust
let shared = owner.share();
world_data.insert(shared.clone());
menu_data.insert(shared);
```

`share()` consomme le propriétaire. Le dernier `SharedResource` détruit retire
la ressource. Copier seulement `.id()` ne prolonge jamais sa durée de vie.

Un `RenderTarget` cloné ou obtenu par `target::get` partage la cible et observe
ses redimensionnements. Les passes et bindings conservent ce handle, même après
le retrait du registre. `target.texture()` et `target.snapshot()` retournent
la texture courante ; ces instantanés restent valides mais ne suivent pas les resize.

## Ce qui est enregistré

Les fonctions de création/enregistrement retournent des propriétaires pour les
textures/arrays/atlas, meshes, pipelines graphiques/compute, cibles,
ensembles de bindings, textes et effets de particules. Les régions d'un atlas
appartiennent à l'atlas ; elles ne constituent pas des propriétaires indépendants.

Les fonctions de recherche retournent un accès à une ressource existante, pas un
nouvel OwnedResource. Les objets wgpu bruts (`Sampler`, shader, texture brute)
ont leur propre durée de vie Rust ; ils ne passent pas tous par une arène Velum.

## RenderData

```rust
use velum::RenderData;

let mut data = RenderData::new();
let position = data.insert([10.0_f32, 20.0]);
data.require_mut(position)?[0] += 1.0;
let value = data.require(position)?;
```

Le stockage utilise une arène de `Box<dyn Any>`. Plusieurs valeurs du même type
peuvent coexister. `RenderDataId<T>` est copiable sans imposer `T: Copy`.
`get/get_mut` retournent Option ; `require/require_mut` retournent une erreur
contenant le type attendu et le handle. `remove` retourne la valeur et invalide
son ID dans ce stockage.

Le type est effacé à l'intérieur, mais les accès publics sont typés. Le conteneur
ne sait pas dessiner un type arbitraire : les opérations choisissent ce qu'elles
lisent et les traits du backend définissent les formats de dessin acceptés.

RenderData n'est pas le conteneur `core::Resources`. Ce dernier stocke une valeur
par type dans des RefCell et sert à l'injection de dépendances côté application.
Ses accès peuvent paniquer en cas d'absence ou de conflit d'emprunt. RenderData
est passé explicitement aux opérations.

## Buffers

Les buffers ne dépendent plus des registres ni de `OwnedResource` / `SharedResource`.
Un `Context` clonable ne contient que la connexion GPU. Chaque `BufferAllocator`
possède une arena indépendante ; plusieurs allocateurs peuvent partager le même
contexte, et plusieurs contextes peuvent utiliser des devices indépendants.

```rust
use velum::backend::{buffer::{self, BufferAllocator}, context::Context};

let context = Context::new(&adapter)?;
let allocator = BufferAllocator::new(&context);
let uniform = buffer::uniform::<[f32; 4]>(&allocator, 1)?;
uniform.write(0, &[[1.0, 0.5, 0.0, 1.0]])?;
let region = uniform.region()?;
let other = uniform.clone();
drop(uniform); // other et region conservent l'allocation.
```

`uniform`, `storage`, `storage_rw`, `storage_vertex`, `vertex`, `index` prennent
un `&BufferAllocator` et retournent directement un `Buffer<T, K>`. Le buffer est
`Clone`, pas `Copy`. Les données sont `bytemuck::Pod`, la capacité est en éléments
et les offsets d'écriture en octets. Les transferts doivent respecter l'alignement
de quatre octets. Les pages conservent leur capacité de 1 Mio par allocation.

Chaque buffer et région conserve un bail partagé sur l'allocation, son allocateur
et son contexte. La dernière référence retire l'allocation logique de l'arena.
Une région ou sous-région reste donc valide sans le buffer typé d'origine.
La composition compare les devices, pas les arenas ni les identifiants de registre.

L'arena alloue linéairement et ne recycle aucun trou isolé. Lorsqu'une page vide
est réutilisée, elle reçoit un **nouveau buffer wgpu**. Son ancien stockage n'est
jamais réécrit ni explicitement détruit par Velum ; wgpu le conserve pour les
encodeurs, commandes non soumises et soumissions qui le référencent encore.
Cette stratégie fonctionne sans ordre global de soumission ni callback par frame,
au prix de recréer le stockage GPU à chaque génération de page vide. Elle ne
synchronise pas les écritures volontaires dans une allocation encore vivante.

`BufferRegion::import(&context, raw, bytes)` conserve un buffer wgpu externe et
vérifie son device sans soumettre de commande. Les usages uniform, storage, vertex,
index ou copie sont pris en charge pour cette vérification. Les buffers réservés
uniquement aux usages indirect/query sont refusés. L'appelant ne doit pas appeler
`destroy()` ni recycler lui-même la mémoire externe pendant son utilisation.

`allocator.memory_stats()` et `buffer::memory_stats(&allocator)` mesurent les
allocations logiques et la capacité courante des pages, pas la mémoire des anciennes
générations encore conservées par wgpu. `report::snapshot_with_allocator(&allocator)`
ajoute ces mesures au rapport de frame. Les rapports sans allocateur explicite
laissent le champ `buffers` à `None`.

Les helpers de rendu historiques conservent leur sélection `Option<ContextId>`
pour les autres ressources ; ils construisent leur allocateur à la frontière de
création. Les manipulations des buffers existants n'utilisent aucun registre.

## Cibles et resize

`TargetSize::Fixed` conserve sa taille. `TargetSize::Window` suit la fenêtre.
`Renderer::resize` remplace les cibles concernées et incrémente leur révision.
Les IDs restent les points d'accès ; résoudre à nouveau un ID après resize.

Une cible lue par un shader doit avoir `TEXTURE_BINDING`, une pièce jointe
`RENDER_ATTACHMENT`, une lecture CPU via copie `COPY_SRC`. Les formats et nombres
d'échantillons doivent correspondre au pipeline. `PassTarget::Surface` est une
destination de frame, pas un RenderTargetId utilisable comme entrée d'effet.

## Contextes

`context::init_with_adapter(adapter)` initialise le contexte par défaut une fois.
`context::create_registered(adapter)` crée un contexte identifié possédé. Les accesseurs
`device`, `queue`, `context` et `texture_storage` acceptent `Option<ContextId>` :
None désigne le défaut.

Cette présence de contextes identifiés ne garantit pas que tous les helpers de
rendu soient indépendants du contexte par défaut. Plusieurs stockages et effets
utilisent encore des fonctions globales/default. Ne pas mélanger des ressources
de devices différents ; l'intégration multidevice complète n'est pas établie.

Les fonctions historiques de création des cibles, textures, samplers, maillages et groupes de textures prennent un `Option<ContextId>` en premier argument. Les fonctions de buffers prennent un `&BufferAllocator`. Passez `None` pour le contexte par défaut ou `Some(contexte.id())` pour un contexte enregistré. Gardez le propriétaire du contexte vivant pendant l’utilisation de ses ressources.
