# Rapport d’intégration du profiler GPU de Velum

## Audit et architecture

L’ancien enregistrement GPU était sélectionné par thread. Le builder de rendu, la liste de passes compute et egui réservaient les timestamps séparément. La résolution dépendait de la fin de frame et le rapport de rendu transportait des mesures antérieures. Le système CPU récent possédait déjà les identités de session, frame et encodeur, les contextes, la publication et une file bornée de profils terminés. Ces éléments sont conservés.

Le nouveau système rattache `GpuProfilingState` au contexte. Il possède les capacités activées, la période des ticks, le pool, les soumissions en cours et les résultats hors frame. Les capacités de l’adapter sont consultées lors de la négociation. La configuration demandée appartient à la session et le niveau effectif est calculé à partir du device. L’enregistrement suit `EncoderProfiling` et garde le contexte de profiling d’origine. Les soumissions ne possèdent aucun `Context`. Seuls les générateurs d’identifiants GPU utilisent des compteurs globaux atomiques.

## Cycle de vie

1. `start_gpu` prépare la participation de la frame. `attach` associe un enregistrement à chaque encodeur éligible. L’inscription est sérialisée avec la fermeture logique par le verrou de session.
2. `pass_writes` préserve les descripteurs utilisateur. `reserve` acquiert un bloc seulement si nécessaire et réserve une paire locale. Les noms statiques des scopes explicites sont empruntés. Les labels de durée de vie courte des descripteurs sont copiés.
3. `resolve` encode les résolutions et copies avant la finalisation wgpu. `EncodedCommands` conserve l’enregistrement et la rétention existante. Avant soumission, le destructeur restitue les blocs et signale l’abandon.
4. `submitted` et `submitted_batch` suivent les appels réels à la queue. Les groupes d’un même appel partagent une identité. `enqueue` démarre les mappings ou met les blocs excédentaires de côté jusqu’au signal de fin de travail. Aucun callback n’effectue l’agrégation.
5. `poll` extrait toutes les lectures prêtes, y compris dans le désordre. `complete` et `decode` convertissent les différences de ticks et libèrent les vues. Les buffers sont démappés avant recyclage. Un échec retire les blocs concernés du circuit de réutilisation.
6. La session possède une référence au résultat GPU et chaque producteur inscrit en possède une. Après fermeture, le retour à une référence unique prouve la fin des producteurs. `finalize_frame` vérifie séparément le rendu, la confirmation CPU et la disponibilité GPU. `finish_ready` alimente la file de profils. Une expiration de 30 secondes permet une sortie partielle. L’application continue à confirmer ses producteurs CPU explicitement.

## API et choix

Le [guide avec deux exemples compilés](profiling-gpu.md) détaille les niveaux, `device_features`, `effective_config`, `configure`, `CommandEncoder::for_frame`, les scopes personnalisés, `frame_status`, `statistics`, `poll`, `take_outside` et `take_completed_frames`. L’ancien booléen `ProfilingConfig.gpu` devient une configuration structurée. Les types et fonctions GPU sont regroupés par responsabilité dans sept fichiers. La représentation CPU et la session existantes sont étendues sur place. Les statistiques de rendu et les diagnostics restent disponibles dans `FrameReport`.

La démo consomme un seul profil CPU/GPU par affichage. Les niveaux avancés reposent sur des closures explicites. Le code wgpu brut hors de ces closures échappe à la mesure automatique. Le délai de 30 secondes dépend du polling. Les limites de ressources sont documentées dans le guide.

## Vérifications

- `cargo test --workspace --features profiling-full --no-fail-fast -- --include-ignored --nocapture` a donné 280 succès, sans échec. La démo Windows a rendu deux images par scène dans une fenêtre masquée. Les neuf passes 2D incluaient particules, flou horizontal et vertical, composition, présentation et egui. Les trois passes 3D incluaient le cube et egui.
- Les trois tests de `gpu_profiling` ont réussi avec `profiling-gpu` seul en debug et avec `profiling-full,standard` en release. Les assertions natives ont été exécutées sur une AMD Radeon RX 7800 XT avec les trois fonctionnalités de timestamps. Elles couvrent notamment les soumissions croisées, la fin tardive, les abandons, la saturation et le recyclage.
- Les 14 configurations de `cargo check -p velum --no-default-features` ont réussi. En dev et release, les choix étaient sans feature, `profiling`, `profiling-cpu`, `profiling-gpu`, `profiling-metrics`, `profiling-full` et `profiling-full,standard`. Les vérifications du workspace par défaut et avec `profiling-gpu` ont aussi réussi. Le projet ne définit pas de feature particules séparée.
- `cargo clippy --workspace --all-targets --features profiling-full` a réussi avec avertissements. `git diff --check` est propre. `cargo fmt --all -- --emit stdout` a réussi. Le contrôle `cargo fmt --all -- --check` signale des différences de style dans le workspace. Le formatage a été limité aux fichiers concernés avec rustfmt et rustfmt-next pour préserver le reste du dépôt.
- La suite a révélé un exemple de particules utilisant deux types supprimés. L’exemple et son guide utilisent désormais un accès ciblé aux vitesses via `ParticleData::velocities_mut`. Les 13 références de diagnostics trybuild ont été actualisées pour le compilateur installé. Les mêmes programmes restent rejetés avec les mêmes codes et motifs d’erreur. La suite a été rejouée sans régénération.

## Limites de validation

La perte physique du device et une défaillance réelle du pilote pendant le mapping n’ont pas été provoquées. Le test d’erreur injecte une absence de données au décodage. La dégradation des niveaux est vérifiée par combinaisons de features et par un device noop. Les autres cartes, plateformes et backends n’ont pas fait l’objet d’une campagne matérielle. L’intégration du panneau est vérifiée par exécution et inspection des profils, sans comparaison visuelle de captures.

## Fichiers créés

- `doc/profiling-gpu.md`
- `doc/rapport-profiling-gpu.md`
- `velum/tests/gpu_profiling.rs`
- `velum/src/profiling/gpu/aggregation.rs`
- `velum/src/profiling/gpu/config.rs`
- `velum/src/profiling/gpu/mod.rs`
- `velum/src/profiling/gpu/pool.rs`
- `velum/src/profiling/gpu/profile.rs`
- `velum/src/profiling/gpu/recording.rs`
- `velum/src/profiling/gpu/submission.rs`

## Fichiers modifiés

- `Cargo.toml`
- `README.md`
- `doc/examples/module_particules.rs`
- `doc/particules.md`
- `src/app/events.rs`
- `src/debug/manager.rs`
- `src/scene/debug_panel.rs`
- `src/scene/resources.rs`
- `velum/src/backend/context.rs`
- `velum/src/backend/encoder/mod.rs`
- `velum/src/backend/mod.rs`
- `velum/src/backend/pass/builder.rs`
- `velum/src/backend/pass/list.rs`
- `velum/src/backend/pass/mod.rs`
- `velum/src/backend/renderer.rs`
- `velum/src/backend/report.rs`
- `velum/src/particle/data.rs`
- `velum/src/profiling/config.rs`
- `velum/src/profiling/frame.rs`
- `velum/src/profiling/integration/completion.rs`
- `velum/src/profiling/integration/configuration.rs`
- `velum/src/profiling/integration/encoder.rs`
- `velum/src/profiling/integration/frame.rs`
- `velum/src/profiling/integration/mod.rs`
- `velum/src/profiling/integration/retrieval.rs`
- `velum/src/profiling/mod.rs`
- `velum/src/profiling/session.rs`
- `velum/tests/infrastructure/fail/backend_alignment.stderr`
- `velum/tests/memory/fail/incorrect_output_unit.stderr`
- `velum/tests/memory/fail/inexact_constructor.stderr`
- `velum/tests/memory/fail/inexact_generic_conversion.stderr`
- `velum/tests/memory/fail/invalid_quantity_constructor.stderr`
- `velum/tests/memory/fail/overflow_conversion.stderr`
- `velum/tests/memory/fail/overflow_input_expression.stderr`
- `velum/tests/memory/fail/zst_ceil_nonzero.stderr`
- `velum/tests/memory/fail/zst_ceil_zero.stderr`
- `velum/tests/memory/fail/zst_exact_nonzero.stderr`
- `velum/tests/memory/fail/zst_exact_zero.stderr`
- `velum/tests/memory/fail/zst_floor_zero.stderr`
- `velum/tests/profiling_features.rs`
- `velum/tests/scratch_ui/fail/non_send_partition.stderr`

## Fichier supprimé

- `velum/src/backend/gpu_profiler.rs`
