# Velum — document de transmission

Date : 14 décembre 2026. Cible : reprise dans une conversation Work du projet.

## Provenance et niveau de certitude

Sources : conversation « Simplifier les ressources Velum » (`6b1cf791-cf9c-83ed-a7b5-02fe2be17f20`), dont seuls cinq échanges récents ont été récupérés ; puis inspection autorisée des modifications Git et des fichiers concernés le 14 décembre 2026.

Ce document remplace la première transmission fondée uniquement sur la conversation. **Observé dans le code** signifie lu dans l'arbre de travail, y compris les fichiers non suivis ; cela ne signifie ni compilé, ni testé, ni commité. **Confirmé par l'utilisateur** désigne une annonce dans la conversation. **Proposition** désigne la suite envisagée, sans réalisation démontrée.

Les décisions anciennes absentes de l'historique ne sont pas reconstituées comme des faits.

## État Git et changements du 14 décembre 2026

Point de départ : `671b618` — `refactor: split shader module into API and handle`.
La refonte shader présente dans l'arbre de travail a été conservée et préparée dans un commit de code distinct de cette transmission : feature wgpu `naga-ir`, analyse Naga, erreurs, source, création centralisée via IR, réflexion conservée dans le handle, adaptation des scènes et notes de conception.

`reflection.rs` (417 lignes) a été remplacé par le répertoire `velum/src/backend/shader/reflection/` :

| Fichier | Responsabilité |
| --- | --- |
| `mod.rs` | Assemblage de la réflexion, recherches et réexports internes des types |
| `binding.rs` | Bindings déclarés, prédicats et collecte des usages par entry point |
| `entry_point.rs` | Métadonnées et construction des entry points |
| `io.rs` | Aplatissement des entrées/sorties |
| `sampling.rs` | Associations texture/sampler |
| `types.rs` | Arène des types et dispositions mémoire Naga |

Le découpage conserve le comportement et les chemins utilisés par le reste du module shader. Seules les fonctions et les quatre champs nécessaires à l'assemblage (`ShaderBinding.name`, `ShaderBinding.location`, `ShaderEntryPoint.name` et `ShaderEntryPoint.stage`) sont visibles dans le module parent ; aucun nouvel accesseur public n'est ajouté. L'invariant d'alignement usages/entry points est conservé.

Validation : `cargo check --workspace --all-targets --locked` réussit. Des avertissements subsistent (imports inutilisés et champs/méthodes non utilisés, notamment les métadonnées de réflexion encore sans accesseurs). Cette commande compile aussi les cibles de tests mais ne les exécute pas ; aucun test GPU ni lancement graphique n'a été effectué. `git diff --check` est également vérifié avant les commits.

## Architecture Context et ressources

### Context

**Observé — `velum/src/backend/context.rs` :** `Context` est clonable et contient `Arc<ContextInner>`, qui possède `wgpu::Device` et `wgpu::Queue`. Il ne stocke pas lui-même les ressources. L'API autonome comprend `init`, `create`, `from_raw`, `device()` et `queue()`.

`same_device` compare d'abord l'identité de l'Arc ; en natif, il compare ensuite les adresses des devices HAL pour les backends pris en charge ; en wasm, il utilise l'égalité des devices. L'import d'un couple device/queue suppose qu'ils proviennent du même appel à `request_device`.

**Coexistence importante :** le fichier conserve aussi un contexte global par défaut, un registre de contextes (`OnceLock`, `RwLock`, `Arena`), `ContextId`, `context(None/Some(id))`, `register`, `create_registered` et leurs fonctions de gestion. L'autonomie des nouvelles ressources ne signifie donc pas que tous les registres globaux ont disparu du projet.

### Allocateurs et buffers

**Observé — `velum/src/backend/buffer/` :**

- `BufferAllocator` possède `Arc<BufferAllocatorInner>` avec un `Context` cloné et une `RwLock<BufferArena>`. Cloner partage l'arène ; `new` crée une arène indépendante.
- `Buffer<T, K>` possède `Arc<AllocationLease>` et des marqueurs de type et d'usage. La lease conserve l'allocateur et l'identifiant d'allocation. Son dernier `Drop` libère l'allocation dans l'arène.
- `BufferRegion` possède le handle wgpu, une plage en octets, un contexte et éventuellement la lease. Clones et sous-régions prolongent la propriété ; une géométrie peut ainsi survivre aux variables locales des buffers typés.
- `BufferRegion::import` permet une vue sur un buffer externe après validation. L'appelant doit respecter le contrat de ne pas détruire ou recycler son stockage pendant l'utilisation ; ce mode n'ajoute pas une lease d'allocation Velum.
- Fonctions libres de création : `storage`, `storage_vertex`, `storage_rw`, `uniform`, `vertex`, `index`, `allocate_in`. Elles prennent un allocateur explicite.

L'arène utilise des pages de **1 Mio**, refuse les tailles nulles et les allocations dépassant une page, et contrôle les débordements. L'alignement combine `COPY_BUFFER_ALIGNMENT` et les limites uniform/storage du device. Les pages sont créées avec l'usage demandé et `COPY_DST`.

L'allocation avance dans les pages compatibles : ce n'est pas une récupération générale des trous individuels. Quand une page n'a plus d'allocations, elle devient réutilisable ; lors de cette réutilisation, son buffer wgpu est remplacé par un nouveau stockage. L'ancien n'est ni réécrit ni explicitement détruit, pour préserver les commandes déjà encodées qui peuvent encore le référencer.

`try_write` reçoit un offset en octets, vérifie les bornes et l'alignement du transfert puis utilise la queue du buffer. `write` est la variante qui panique sur erreur. `resolve_binding` conserve aussi une lease dans le binding résolu. `memory_stats` expose allocations actives, octets actifs et capacité des pages ; ce dernier chiffre ne décrit pas nécessairement toute la mémoire encore retenue par wgpu pour d'anciennes commandes.

### Samplers

**Observé — `velum/src/backend/sampler/` :** `Sampler<K>` possède directement son `Context`, son `wgpu::Sampler` et un marqueur. Il implémente `Bindable` selon `SamplingKind`. Les marqueurs sont `Filtering`, `NonFiltering` et `Comparison`.

La création interne valide le descripteur avant l'appel wgpu : comparaison interdite pour les deux premiers types ; filtrage linéaire et anisotropie supérieure à 1 interdits pour `NonFiltering` ; comparaison requise pour `Comparison`. Le wrapper ne conserve pas le descripteur et ne possède pas d'Arc propre dans sa définition actuelle.

Les fonctions libres incluent `filtering`, `non_filtering`, `comparison`, `pixel_art`, `nearest` et `bilinear`. Particularité observée : `pixel_art` retourne `Sampler<Filtering>` malgré ses filtres nearest ; le marqueur décrit le type de binding choisi. L'ancien `SamplerBuilder` coexiste et retourne un sampler wgpu brut via le contexte global ou un `ContextId`.

### Géométries

**Observé — `velum/src/backend/geometry.rs` :** `Geometry` est une description clonable composée de `Vec<VertexBuffer>`, d'un `Option<IndexBuffer>`, d'une plage `elements` et de `base_vertex`. Chaque vertex buffer associe slot et `BufferRegion` ; l'index buffer associe région et format.

`generated` crée une géométrie sans buffer. `from_regions` assemble une description. `from_mesh` vérifie les données CPU, alloue vertices et indices avec un `BufferAllocator`, écrit les données et conserve des régions propriétaires ; les indices sont en `Uint32`.

`validate_for` vérifie notamment device et usages des régions, plage non inversée, slots uniques et autorisés, alignement des sommets et indices, borne de la plage d'indices et présence d'indices si `base_vertex` est non nul. Cela ne démontre pas à lui seul la compatibilité des formats de vertex avec tous les pipelines : le contrat avec le pipeline reste nécessaire.

## Source, analyse et création des shaders

### Source et erreurs

**Observé — `source.rs` :** `ShaderSource` contient `label: Option<String>`, `code: String`, `origin: ShaderOrigin`. Les origines sont `Inline` et `File(PathBuf)`.

**Limite d'API actuelle :** `source` est un module privé et `ShaderSource`/`ShaderOrigin` ne sont pas réexportés par `shader/mod.rs`, alors que `create` est public et prend `ShaderSource`. La construction externe directe de cette source n'est donc pas commodément accessible par un chemin public ; les helpers `from_file` et `from_wgsl` constituent les entrées utilisables. Régler cette exposition avant de considérer l'API manuelle stabilisée.

`ShaderError` contient `Io`, `Parse`, `Validation` (erreur avec span boxée) et `Layout`. Les conversions `From`, `Display` et `Error::source` sont présentes, y compris la conversion de `LayoutError`. Il n'existe pas de variante capturant les erreurs de création wgpu dans ce code.

### Analyse Naga

**Observé — `analysis.rs` :** `ShaderAnalysis` conserve `naga::Module` et `naga::valid::ModuleInfo`. `analyze` parse le WGSL avec `parse_str`, puis valide avec `ValidationFlags::all()` et les capabilities reçues.

`capabilities(device)` part des capabilities Naga par défaut et ajuste de nombreux drapeaux à partir des features **activées sur le device** : types numériques, tableaux de bindings et indexation, atomiques, multiview, sous-groupes, ray query/tracing, mesh shaders et autres extensions. Ce mapping est présent ; son exhaustivité et sa correspondance sémantique complète n'ont pas été validées ici.

### Construction unique et stockage

**Observé — `api.rs` et `handle.rs` :**

```text
from_file (lecture UTF-8) / from_wgsl (copie de la chaîne)
  → ShaderSource
  → create(context, source)
  → capabilities → analyse Naga → reflection::extract
  → ShaderSource::Naga(Cow::Owned(analysis.module))
  → device.create_shader_module
  → Shader { Arc<ShaderInner> }
```

Les trois fonctions retournent `Result<Shader, ShaderError>`. `ShaderInner` conserve `context`, `module` et `reflection`. Il ne conserve ni source WGSL ni origine ni `ModuleInfo`. La réflexion est extraite avant le déplacement du module vers wgpu.

Accesseurs de `Shader` : `context() -> &Context`, `module() -> wgpu::ShaderModule` (clone du handle), `reflection() -> &ShaderReflection`.

Le passage par l'IR évite de redonner le texte WGSL à parser à wgpu ; il ne signifie pas que wgpu abandonne ses validations. Les erreurs d'analyse/réflexion remontent par `Result`, mais aucune error scope wgpu n'est installée dans `create` pour convertir les erreurs de création en `ShaderError`.

### Conflit Naga 30/31 : historique et état local

**Historique :** une erreur `E0271` signalait deux versions de Naga, 30.0.1 et 31.0.1, et des types `Module` incompatibles. Après le diagnostic, l'utilisateur a confirmé la correction.

**Observé maintenant :** la dépendance workspace est `wgpu = { version = "30.0.1", features = ["trace", "naga-ir"] }`. `velum/Cargo.toml` hérite de cette dépendance et ne déclare pas de dépendance directe Naga. `shader/mod.rs` fait `pub use wgpu::naga`, utilisé par l'analyse, les erreurs et la réflexion. Le `Cargo.lock` lu contient une entrée `naga` en version `30.0.1` ; aucune version Naga 31 n'y a été relevée.

Ne pas conserver la recommandation historique « passer à Naga 31 » comme instruction actuelle : le choix constaté est de suivre les types réexportés par le wgpu du workspace. Le graphe effectif n'a pas été vérifié avec `cargo tree` ; la compilation du workspace et de toutes ses cibles a réussi avec `--locked`.

## Réflexion effectivement implémentée

Référence : `velum/src/backend/shader/reflection/`, réparti par responsabilité comme décrit ci-dessus.

### Bindings et usages en un parcours des globales

`extract_bindings(module, info)` retourne `(Vec<ShaderBinding>, Vec<Vec<BindingUsage>>)`. Il parcourt les variables globales une fois, ignore celles sans resource binding et collecte toutes les ressources déclarées, même inutilisées.

Pour chaque globale liée, une boucle sur les entry points lit `info.get_entry_point(index)[handle]`. Un usage n'est ajouté que si `GlobalUse` n'est pas vide. Il s'agit donc d'un parcours des globales avec boucle interne sur les entry points, pas d'une seule passe sur tout le shader ni d'une complexité linéaire indépendante de leur nombre.

`ShaderBinding` conserve nom, `(group, binding)` Naga, address space et handle de type. `BindingUsage` conserve la localisation et les flags `GlobalUse`.

### Invariant exact des vecteurs

Le vecteur externe `usages` est initialisé avec **exactement autant de vecteurs que `module.entry_points`**, dans le même ordre. Pour tout indice `i`, `usages[i]` ne contient que les bindings utilisés par `module.entry_points[i]`. Un entry point sans ressource garde un vecteur vide : il ne faut jamais supprimer cette entrée externe.

`extract` associe ensuite `module.entry_points.iter().zip(usages).enumerate()`. Cet invariant évite de décaler les usages et l'index transmis à `ModuleInfo::get_entry_point`. Il ne dit pas que tous les vecteurs internes ont la même longueur que la liste complète des bindings.

### Types et Layouter

`ShaderTypes` possède une copie de `module.types` (`UniqueArena<Type>`) et un `naga::proc::Layouter`. L'extraction appelle `layouts.update(module.to_ctx())?`, puis clone l'arène. Les handles réfléchis sont ainsi résolus dans cette arène conservée après déplacement du module vers wgpu.

Accesseurs : `get(handle) -> &naga::Type`, `layout(handle) -> &naga::proc::TypeLayout`. Ils indexent directement les collections : ce ne sont pas des recherches faillibles pour handles arbitraires. Le layout mémoire Naga ne doit pas être confondu avec une description de vertex buffer.

### IO aplaties et entry points

`extract_io` produit une feuille `ShaderIo` dès qu'un binding IO est présent : nom optionnel, handle de type et `naga::Binding` cloné. Sans binding, il descend récursivement dans les membres d'une structure. Tout autre cas utilise `unreachable!`, en supposant une analyse déjà validée.

Les inputs viennent des arguments ; les outputs du résultat optionnel. Le nom initial d'un résultat direct est `None` ; les membres utilisent leur propre nom. Aucun chemin hiérarchique complet de membre n'est conservé.

`ShaderEntryPoint` conserve nom, stage, early depth test, taille du workgroup, inputs, champ `output`, usages et sampling pairs. Ces données sont présentes mais leurs champs sont privés et aucun accesseur dédié n'est défini dans le fichier inspecté.

### Sampling pairs

`extract_sampling` utilise `FunctionInfo::sampling_set` pour chaque entry point et transforme les handles image/sampler en `ResourceBinding`. `SamplingPair` conserve `image` et `sampler`. Les bindings sont exigés par `expect` ; l'ordre de sortie n'est pas explicitement trié.

Ce code collecte les associations connues de Naga ; il ne construit pas encore des layouts ni une validation Velum complète de filtrage/comparaison. Un accès texture sans sampler ne doit pas être supposé représenté par une paire.

### Accesseurs et limites d'exposition

`ShaderReflection` possède types, entry points et bindings. Accesseurs présents :

| Accesseur | Résultat |
| --- | --- |
| `types()` | Référence sur `ShaderTypes` |
| `entry_points()` | Slice des entry points |
| `bindings()` | Slice des bindings déclarés |
| `entry_point(name, stage)` | Première correspondance, ou `None` |
| `binding_by_name(name)` | Première correspondance, ou `None` |
| `bindings_at(group, binding)` | Itérateur filtré |

`ShaderBinding` expose `type_inner`, `is_texture`, `is_sampler`, `is_uniform`, `is_storage`, `is_buffer` et `storage_access`. Les deux premiers prédicats inspectent directement le `TypeInner` ; ils ne déroulent pas un éventuel wrapper `BindingArray`.

**À compléter pour exploiter la réflexion depuis les futurs layouts :** accès aux localisations, noms, types IO, métadonnées des entry points, usages et sampling pairs. `ShaderIo`, `BindingUsage` et `SamplingPair` n'ont pas d'accesseurs dans le code lu. Le module `reflection` est privé et ses types ne sont pas réexportés explicitement ; certaines valeurs restent accessibles par inférence via `Shader::reflection`, mais leurs chemins publics et leur ergonomie doivent être clarifiés.

## Décisions et limites v0.1.0

Le manifeste de Velum annonce `0.1.0`. La conversation qualifiait la conception shader de terminée après la correction du conflit ; cette appréciation ne vaut pas validation d'une release.

| Sujet | État actuel établi |
| --- | --- |
| Ressources avec contexte explicite | Présentes pour buffers, samplers typés et shaders |
| Suppression de tous les registres | Non réalisée : des API globales coexistent |
| Création shader analysée/réfléchie via IR | Présente dans l'arbre local |
| Erreurs IO, parse, validation Naga et layout | Converties en `ShaderError` |
| Erreurs de création wgpu dans ce `Result` | Non capturées explicitement |
| Source et origine conservées dans Shader | Non ; conservation future proposée |
| Hot reload | Proposition future, non démontrée |
| Accesseurs complets de réflexion | À compléter |
| Compilation et tests de la refonte shader | `cargo check --workspace --all-targets --locked` réussi ; tests non exécutés |

La liste exhaustive des fonctionnalités volontairement reportées après v0.1.0 reste inconnue : les limites observées ne doivent pas être présentées comme des exclusions produit décidées.

## Tests à prévoir

Les trois axes explicitement recommandés dans la conversation sont : interfaces structurées, bindings inutilisés et shaders à plusieurs entry points.

Compléments proposés pour sécuriser les contrats avant les layouts :

1. Sources inline/fichier, échec de lecture, WGSL invalide et erreurs de validation.
2. Correspondance exacte bindings/usages ; ressources utilisées par un seul entry point, par plusieurs, ou via une fonction appelée.
3. Invariant des vecteurs après collecte : même longueur et même ordre que les entry points, y compris si un entry point n'utilise aucun binding ; préserver cette relation lors de tout futur filtrage ou tri.
4. Types et dispositions mémoire : structures avec padding, tableaux, matrices et cas non pris en charge ; cohérence des erreurs de layout.
5. IO directes et structurées, locations et builtins, séparation des stages et conservation des informations après aplatissement.
6. Sampling pairs : plusieurs samplers pour une texture, réutilisation entre entry points, sampling de comparaison et accès sans sampler.
7. Accesseurs : recherche absente, sélection d'entry point et cohérence des données exposées.
8. Test d'intégration de création avec `naga-ir` et features retenues ; vérifier que la réflexion reste utilisable après transfert de `analysis.module` à wgpu.

Ces tests sont à préparer selon l'API réelle ; aucun n'est annoncé comme exécuté ici.

## Prochaine étape : BindGroupLayout, puis pipelines et matériaux

**Ordre proposé dans la conversation, à articuler avec le code existant décrit ci-dessous :**

| Module | Responsabilité envisagée |
| --- | --- |
| `BindGroupLayout` | Décrire les ressources attendues dans un groupe |
| `PipelineLayout` | Regrouper les layouts |
| `PipelineInterface` | Exploiter et fusionner les réflexions des shaders |
| `RenderPipeline` | Construire les pipelines graphiques 2D et 3D |
| `ComputePipeline` | Construire les pipelines de calcul |
| `BindGroup` | Associer les ressources concrètes aux layouts |
| `Material` | Gérer les ressources et paramètres d'un matériau |

**Existant observé à prendre en compte :** `bind_group.rs` propose déjà `BindGroupLayoutBuilder` et `BindGroupBuilder` produisant des handles wgpu. `bindings.rs` définit `BindingSchema`, `GroupSchema`, leur normalisation et la résolution de layouts/ressources. La normalisation trie groupes et bindings, refuse les doublons et les visibilités vides. Les modules pipeline contiennent déjà des builders render/compute, `PipelineDescriptor`, `PipelineContext` et du stockage par identifiants. `Material` contient un `SharedResource<PipelineId>` et des bindings partagés, avec enregistrement et validation.

La suite discutée est donc une **refonte ou nouvelle couche autonome à articuler avec ces API**, pas la première apparition de pipelines ou matériaux dans Velum. Aucun remplacement de cet existant par la nouvelle réflexion n'est démontré par les modifications Git examinées.

La décision ouverte pour le nouveau `BindGroupLayout` est de simplement encapsuler le handle wgpu ou de conserver aussi son descripteur. La préférence exprimée dans la conversation allait à la conservation du descripteur pour validation et comparaison ; elle reste une proposition.

Ordre pratique proposé :

1. Compléter l'exposition publique de `ShaderSource` et des données de réflexion nécessaires.
2. Définir la ressource autonome `BindGroupLayout`, son contexte, son descripteur conservé ou non et sa construction manuelle.
3. Définir la conversion de réflexion vers des entrées wgpu, avec politique explicite pour bindings inutilisés, tableaux, tailles minimales et sampling.
4. Fusionner les interfaces des entry points sélectionnés : compatibilité par `(group, binding)` et union des visibilités ; ne pas agréger indistinctement tous les entry points.
5. Construire `PipelineLayout`, puis intégrer render/compute, bind groups et matériaux en prévoyant la migration des API existantes.

## Validation de cette transmission et reprise Work

Inspection réalisée : état Git, diff des fichiers suivis, lecture des quatre nouveaux fichiers shader et des modules ressources associés, manifestes, entrée Naga du lockfile et repérage des tests existants. Le découpage de la réflexion décrit ci-dessus a ensuite été réalisé et compilé avec succès.

Des tests de buffers existent déjà dans `velum/tests/buffer_allocator.rs`, notamment `allocation_owners_devices_and_imports` et `pending_encoders_and_submissions_never_reuse_retired_storage`. Des tests de schémas, matériaux et rendu GPU existent aussi dans `material_api.rs` et `material_gpu.rs`. Leur présence ne prouve pas leur succès actuel. Aucun test dédié n'a été trouvé dans les fichiers du nouveau module shader inspectés.

> Reprendre Velum à partir des commits de refonte shader et de transmission du 14 décembre 2026 (voir `git log`). La création Shader centralise analyse Naga, réflexion et passage de l'IR à wgpu ; les imports utilisent `wgpu::naga`. Préserver l'alignement exact entre le vecteur externe des usages et les entry points. Compléter les accesseurs de réflexion et l'exposition de ShaderSource avant leur utilisation dans la refonte BindGroupLayout. Les systèmes historiques de contextes globaux, bindings, pipelines et matériaux existent encore : décider leur articulation avec les ressources autonomes. La compilation de toutes les cibles est vérifiée ; exécuter les tests pertinents avant d'annoncer une validation fonctionnelle ou GPU. Les propositions de ce document restent à décider explicitement.
