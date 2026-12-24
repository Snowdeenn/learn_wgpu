# Métriques typées de Velum

## Installation et usage

Activer `profiling-metrics` ou `profiling-full`. Les scopes CPU sont facultatifs. Sur un contexte GPU, utiliser `profiling::configure` avec `metrics: true`, ou `profiling::enable`. Le catalogue natif est initialisé une fois lors de la création de la première session de métriques. Les noms `velum.*` lui sont réservés. Les identifiants sont propres au processus. Une définition réutilise son identifiant si son nom, sa description, son genre, le type concret de son unité et ses bornes correspondent.

```rust
use velum::profiling::{self as p, metrics::*};

let mut session = p::create_session(p::ProfilingConfig {
    metrics: true,
    ..p::ProfilingConfig::DISABLED
});
let uploaded = register_counter::<ByteUnit>("app.bytes", "Octets transmis").unwrap();
let active = register_gauge::<ElementUnit>("app.active", "Éléments actifs").unwrap();
let latency = register_histogram(
    "app.latency", "Durée de traitement",
    HistogramConfig::new([100, 1_000, 10_000].map(nanoseconds))
).unwrap();

let before = snapshot(&session);
p::with_context(p::session_context(&session), || {
    counter::increment(uploaded, bytes(4096));
    gauge::set(active, elements(100));
    gauge::increment(active, elements(10));
    gauge::decrement(active, elements(5));
    velum::record_metric!(histogram::observe(latency, nanoseconds(1500)));
});
p::publish_current();
p::collect(&mut session);
let after = snapshot(&session);
let period = delta(&before, &after).unwrap();
assert_eq!(period.exact_counter(uploaded), Some(bytes(4096)));
assert_eq!(period.gauge(active).value(), Some(elements(105)));
assert_eq!(period.histogram(latency).unwrap().percentile_interval(95),
           Some((Some(1000), Some(10000))));
```

Hors contexte, les opérations ordinaires ignorent la mesure mais Rust évalue leurs arguments. Sans la feature, `record_metric!` élimine l’expression entière. Avec la feature, la macro vérifie aussi le contexte actif. Le registre reste disponible même sans collecte. Les unités d’opérations sont `OperationUnit` et `OperationQuantity`. Les traits mémoire `CountUnit` et `CountQuantity` conservent leur rôle.

## Frontières de collecte

| Vue | Signification |
| --- | --- |
| `snapshot`, `context_snapshot` | Cumul des lots déjà consommés par la session et lecture des jauges |
| `outside_snapshot` | Cumul des contributions sans frame, sans les jauges globales |
| `FrameProfile.metrics` | Contributions reçues pour cet identifiant de frame avant sa clôture de collecte et jauges à cette frontière |
| `delta` | Différence de deux cumuls ordonnés de même session et de même vue, avec la lecture finale des jauges |

Les quatre vues se recouvrent. Un upload pendant `with_session` avant `with_frame` apparaît dans le cumul, le hors-frame et la période qui collecte le lot. Il ne faut additionner aucune de ces vues. Deux frames simultanées peuvent contribuer à la même période. Les temps de début et fin du delta délimitent les captures et ne datent pas les observations individuelles.

Chaque producteur installe son contexte et appelle `publish_current` avant de signaler sa fin. Le propriétaire synchronise les producteurs puis appelle `complete_cpu_collection` ou `complete_profiled_frame_cpu`. Une inbox vide ne suffit pas. Le renderer publie le thread courant à la fermeture logique, y compris en cas d'abandon. Sans scopes CPU actifs, il capture à cette fermeture. Les workers doivent donc avoir publié avant cette frontière. Une session manuelle peut explicitement différer la clôture. Un ticket en attente rend la capture partielle. Un worker qui n'a encore rien écrit ne peut être détecté automatiquement.

Une fois la capture effectuée, attendre le GPU ne change plus les mesures. Les contributions arrivées après coup restent dans le cumul et sont comptées dans `CollectionReport.late_metric_partitions`. Les pertes GPU connues au readback peuvent ainsi apparaître dans une période ultérieure. Le rapport GPU reste la référence pour les résultats finaux par frame.

## Qualité et concurrence

- Chaque thread utilise le collecteur existant avec au maximum 64 partitions locales. L’accès courant compare la session et la frame. Un changement peut parcourir la petite liste. Le premier accès résout la destination. Le premier enregistrement après publication réarme le suivi du lot. Les écritures suivantes modifient seulement le stockage local.
- Les lots passent par `CollectorBatch`, `SessionBatch` et l’inbox bornée à 64 lots. Les cumuls sont mis à jour à la consommation. Les tableaux source sont remis à zéro et réutilisés. Un lot refusé, une éviction ou un abandon du collecteur incrémente les pertes des vues concernées. Les pertes de session restent visibles de manière conservatrice sur les deltas ultérieurs.
- Le cache de jauges conserve les slots résolus d’une seule session et une référence faible à son inbox. Le verrou structurel intervient à la résolution. Un mot atomique de 64 bits associe valeur sur 61 bits, initialisation, dépassement et passage sous zéro. Les mises à jour utilisent `Relaxed` et peuvent réessayer sous contention. Plusieurs lectures de jauges ne forment pas une transaction.
- `quality()` décrit la collecte. `sample(id).quality` ajoute les indicateurs du slot. Une absence signifie zéro pour un compteur disponible, aucune valeur pour une jauge et aucune observation pour un histogramme. Préférer `exact_counter` pour l’affichage. Les différences arithmétiques saturées sont signalées comme indisponibles. Les valeurs brutes ne doivent alors pas servir à une estimation.
- De 1 à 255 bornes strictement croissantes donnent 2 à 256 buckets disjoints. La borne supérieure est incluse. Le dernier accepte les valeurs au-delà de la dernière borne. Le rang d’un percentile donne un intervalle, avec `None` pour une extrémité ouverte. Les compteurs et la somme en `u128` saturent. Les deltas ne déduisent jamais les extrema de l’intervalle.

## Producteurs et migration

| Source | Mesure et choix |
| --- | --- |
| Passes et encoders | Les méthodes directes de Velum comptent les commandes encodées après l'appel. Les anciens incréments dans les objets, effets et helpers compute ont été retirés. Les commandes via les objets wgpu bruts restent opaques. |
| Objets | Batches encodés non vides et distribution du nombre d’instances par batch. |
| Buffers, textures et instances | Payload transmis, sans padding interne du pilote. Les octets d’instances ont leur propre catégorie. Les créations de textures dans les constructeurs instrumentés sont suivies. La dernière référence à un wrapper ne prouve pas une destruction GPU. |
| Arènes mémoire | Références faibles par contexte et lecture des arènes vivantes à chaque capture, dès la première après activation. Les allocations antérieures ne sont pas comptées comme nouvelles. Les pages actives contiennent au moins une allocation. La capacité inclut aussi les pages libres. Une arène occupée donne une capture partielle. Cette vue logique ne mesure pas la VRAM physique. |
| Scratch et instances | Chunks préparés, rejets, remises à zéro, capacité et maximum entre deux remises à zéro. Les statistiques optionnelles de durée de vie du scratch restent accessibles séparément. |
| Particules | Demandes, succès, rejets et expirations. Nombre vivant et capacité échantillonnés par effet mis à jour. Ces distributions ne constituent pas un total instantané de tous les effets. |
| Pipelines et bindings | Créations et durées CPU des constructions instrumentées, résolutions réussies et créations de groupes. |
| GPU | Soumissions en vol et blocs en usage lus dans le pool, créations par session, timestamps perdus et échecs par encoder. Aucun nouveau wait GPU. |

`FrameReport`, `FrameStatistics`, `RenderStatistics` et `UploadStatistics` restent l’API fonctionnelle locale des exemples et du renderer, disponible sans profiling. Leur remise à zéro dans `report::begin` ne touche pas aux cumuls. Le panneau de démo utilise la dernière frame collectée pour le rendu et deux captures de session pour les uploads. La première période sans point de départ est indisponible.

## Fichiers

### Créés

- `doc/profiling-metrics.md`
- `velum/benches/metrics.rs`
- `velum/src/profiling/metrics/builtin.rs`
- `velum/src/profiling/metrics/local.rs`
- `velum/src/profiling/metrics/snapshot.rs`
- `velum/src/profiling/metrics/tests.rs`

### Adaptés

Le répertoire des métriques existait localement sans être suivi par Git. La liste distingue les nouveaux modules des fichiers déjà présents au début de la tâche.

- `src/app/events.rs`
- `src/scene/debug_panel.rs`
- `src/scene/resources.rs`
- `velum/Cargo.toml`
- `velum/benches/scratch.rs`
- `velum/src/backend/bind_group.rs`
- `velum/src/backend/bindings/builder.rs`
- `velum/src/backend/bindings/resolution.rs`
- `velum/src/backend/buffer/allocator.rs`
- `velum/src/backend/buffer/api.rs`
- `velum/src/backend/buffer/mod.rs`
- `velum/src/backend/context.rs`
- `velum/src/backend/encoder/mod.rs`
- `velum/src/backend/instances/gpu.rs`
- `velum/src/backend/object.rs`
- `velum/src/backend/pass/builder.rs`
- `velum/src/backend/pass/list.rs`
- `velum/src/backend/pass/mod.rs`
- `velum/src/backend/pipeline/compute.rs`
- `velum/src/backend/pipeline/material.rs`
- `velum/src/backend/pipeline/mod.rs`
- `velum/src/backend/renderer.rs`
- `velum/src/backend/report.rs`
- `velum/src/backend/texture/array.rs`
- `velum/src/backend/texture/builder.rs`
- `velum/src/backend/texture/loading.rs`
- `velum/src/backend/texture/resource.rs`
- `velum/src/collections/scratch/storage.rs`
- `velum/src/effects/blur.rs`
- `velum/src/effects/composite.rs`
- `velum/src/effects/present.rs`
- `velum/src/particle/effect.rs`
- `velum/src/particle/tests.rs`
- `velum/src/profiling/collector/batch.rs`
- `velum/src/profiling/collector/storage.rs`
- `velum/src/profiling/context.rs`
- `velum/src/profiling/frame.rs`
- `velum/src/profiling/gpu/pool.rs`
- `velum/src/profiling/gpu/recording.rs`
- `velum/src/profiling/gpu/submission.rs`
- `velum/src/profiling/integration/completion.rs`
- `velum/src/profiling/integration/configuration.rs`
- `velum/src/profiling/mod.rs`
- `velum/src/profiling/pipeline_tests.rs`
- `velum/src/profiling/publication/inbox.rs`
- `velum/src/profiling/publication/mod.rs`
- `velum/src/profiling/session.rs`
- `velum/tests/gpu_profiling.rs`
- `velum/tests/infrastructure/fail/raw_byte_capacity.stderr`
- `velum/tests/memory/fail/incompatible_dimensions.stderr`
- `velum/tests/memory/fail/override_conversion.stderr`
- `velum/tests/profiling_features.rs`
- `velum/tests/scratch_ui/fail/complex_plan_no_arbitrary_writer.stderr`
- `velum/tests/scratch_ui/fail/finished_cannot_write.stderr`
- `velum/tests/scratch_ui/fail/reset_borrowed.stderr`
- `velum/src/profiling/metrics/counter.rs`
- `velum/src/profiling/metrics/descriptor.rs`
- `velum/src/profiling/metrics/error.rs`
- `velum/src/profiling/metrics/gauge.rs`
- `velum/src/profiling/metrics/histogram.rs`
- `velum/src/profiling/metrics/identity.rs`
- `velum/src/profiling/metrics/kind.rs`
- `velum/src/profiling/metrics/mod.rs`
- `velum/src/profiling/metrics/registry.rs`
- `velum/src/profiling/metrics/storage/counter.rs`
- `velum/src/profiling/metrics/storage/gauge.rs`
- `velum/src/profiling/metrics/storage/histogram.rs`
- `velum/src/profiling/metrics/storage/mod.rs`
- `velum/src/profiling/metrics/storage/shared.rs`
- `velum/src/profiling/metrics/storage/slot.rs`
- `velum/src/profiling/metrics/unit.rs`
- `velum/src/profiling/metrics/value.rs`
