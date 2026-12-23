# Mesurer le GPU avec Velum

Lancer la démo avec `cargo run --release --features profiling-full` pour voir les scopes CPU et GPU dans le panneau Métriques. `profiling-gpu` suffit pour les timestamps GPU. Sans cette feature, Velum conserve les types de configuration communs et élimine les enregistrements, le pool et les lectures GPU. Les particules appartiennent au moteur de base. La démo active déjà `standard`.

## Device et niveaux

La configuration initiale du moteur est désactivée. Quand `profiling-gpu` est compilé, `backend::context::create`, `init` et le renderer demandent les capacités cumulatives disponibles en conservant toutes les features requises par le descripteur. Un device importé via `Context::from_device` conserve ses propres features. Pour préparer soi-même son descripteur, utiliser `gpu::device_features(required, adapter.features(), level)` avant `request_device`.

| Niveau | Feature wgpu supplémentaire | Mesures |
| --- | --- | --- |
| Disabled | aucune | aucune réservation |
| Passes | TIMESTAMP_QUERY | début et fin des passes render et compute |
| Encoders | TIMESTAMP_QUERY_INSIDE_ENCODERS | opérations explicites via encoder_scope |
| Detailed | TIMESTAMP_QUERY_INSIDE_PASSES | scopes internes via render_scope et compute_scope |

Comparer `gpu::capabilities(adapter.features())` et `gpu::device_capabilities(context)`. `profiling::configuration` donne la demande et `gpu::effective_config` le niveau cumulatif utilisable. Une feature absente du device nécessite de recréer ce dernier. Le niveau descend automatiquement au dernier niveau utilisable.

## Exemple minimal hors écran

L’exemple reçoit un contexte et une vue de rendu. Configurer une seule fois, puis récupérer les résultats régulièrement, y compris après la dernière soumission.

```rust
use velum::backend::{context::Context, renderer::OffscreenFrame};
use velum::profiling::{self, ProfilingConfig, gpu};

fn render(context: &Context, view: wgpu::TextureView) {
    profiling::configure(context, ProfilingConfig {
        gpu: gpu::GpuProfilingConfig {
            level: gpu::GpuProfilingLevel::Passes,
            ..Default::default()
        },
        ..ProfilingConfig::DISABLED
    }).unwrap();
    let mut frame = OffscreenFrame::new(context, view).unwrap();
    let (encoder, _) = frame.render_parts();
    drop(encoder.begin_compute_pass(&Default::default()));
    frame.finish();
}

fn collect(context: &Context) {
    for frame in profiling::take_completed_frames(context).unwrap() {
        println!("{:?} {:?} {:?}", frame.frame, frame.outcome, frame.gpu.status);
        for encoder in frame.gpu.encoders {
            for scope in encoder.scopes {
                println!("{:?} {} {:?}", encoder.encoder, scope.name, scope.duration);
            }
        }
    }
}
```

Avec `profiling-full`, `profiling::enable(context)` demande également la collecte CPU. Installer le contexte avec `with_frame`, `with_offscreen_frame` ou `enter_encoder_context`. Après la fermeture logique et la publication des derniers producteurs CPU, appeler `complete_profiled_frame_cpu(context, id)` pour chaque frame CPU, y compris en cas d’abandon. `pending_profiled_frames` liste les confirmations CPU attendues. Un inbox vide ne clôt pas la collecte.

## Plusieurs encodeurs

```rust
use velum::backend::{encoder::{CommandEncoder, submit_all}, renderer::OffscreenFrame};
use velum::profiling::gpu;

fn extra(frame: &mut OffscreenFrame) {
    let (main, _) = frame.render_parts();
    let mut a = CommandEncoder::for_frame(main, Some("préparation"));
    let mut b = CommandEncoder::for_frame(main, Some("calcul"));
    gpu::encoder_scope(&mut a, "marqueur", |raw| raw.insert_debug_marker("préparation"));
    {
        let mut pass = b.begin_compute_pass(&Default::default());
        gpu::compute_scope(&mut pass, "groupe", |raw| raw.insert_debug_marker("groupe"));
    }
    submit_all(main.context(), [a, b]).unwrap();
}
```

Créer les encodeurs associés avant de fermer la frame. Un encodeur déjà enregistré peut être soumis après `finish` avec `encoder::submit(encoder.finish())`. Une soumission groupée partage un `SubmissionId` et conserve le contexte et l’identité de chaque encodeur. `CommandEncoder::new` produit du travail hors frame, récupérable via `gpu::take_outside(context)`. Les encodeurs indépendants conservent leur session et leur niveau lors d’une reconfiguration. Les limites du pool sont partagées par contexte. `configure` et `disable` renvoient `Busy` si une frame de la session attend encore sa clôture ou sa collecte.

Les passes créées directement sur `encoder_mut()` échappent à l’instrumentation automatique. Utiliser `encoder_scope` pour entourer le code brut. Les closures s’exécutent aussi si le niveau manque. Les descripteurs avec `timestamp_writes` utilisateur restent intacts. Un scope interne reçoit le parent GPU de sa passe uniquement si celle-ci est mesurée par Velum.

## Propriété et collecte

Chaque contexte possède son pool et ses files. Les clones les partagent. Un bloc contient un QuerySet et deux buffers. Le pool prête le bloc entier à un encodeur qui réserve localement deux indices consécutifs par scope. La finalisation résout uniquement le préfixe écrit, à l’offset zéro, puis copie 8 octets par index. Les commandes finalisées possèdent ces blocs jusqu’à leur abandon ou à leur soumission. Un abandon restitue les blocs sans lancer de mapping.

Après soumission, chaque callback de mapping signale son résultat par un état atomique. `gpu::poll`, le début d’une frame et la récupération des profils font progresser la collecte sans attente GPU. La lecture libère la vue avant le démappage et le recyclage. Un bloc en erreur est retiré. Le contexte ne dépend pas du thread de création. Les appels à poll et aux callbacks wgpu se font hors verrou des soumissions. La configuration prend le verrou de session avant celui du pool, jamais dans l’ordre inverse.

Chaque producteur conserve une référence au résultat de sa frame jusqu’à publication ou abandon. Consulter `gpu::frame_status(context, id)` avant le retrait du profil. La fermeture interdit les nouvelles inscriptions. Une frame rejoint la file terminée après fermeture, confirmation CPU si nécessaire et restitution des participations GPU. Les résultats peuvent arriver dans le désordre. Après 30 secondes de fermeture, un poll peut rendre un profil partiel en comptant chaque producteur manquant comme une perte. Les lectures expirent séparément après 30 secondes. Une arrivée après expiration ne modifie aucun profil publié.

## Capacité et interprétation

- Par défaut, 128 queries donnent 64 paires, avec 32 blocs et 8 soumissions en lecture par contexte. La taille doit être paire entre 2 et 4 096. Les deux limites doivent être comprises entre 1 et 1 024.
- Une soumission consomme une place par contexte propriétaire, quel que soit le nombre d’encodeurs. Si cette file est pleine, Velum compte les mesures perdues et garde les blocs jusqu’au signal de fin de la queue. Quand le pool est plein, l’encodage continue sans la mesure. Consulter `gpu::statistics`, `frame.gpu.lost`, `abandoned` et `profiling::dropped_profile_count`.
- Les files terminées conservent 64 frames et 64 profils hors frame. Une frame accepte au plus 1 024 profils d’encodeur et 65 536 scopes. Un profil qui dépasserait ces limites est écarté et comptabilisé.
- `Disabled` et `Unsupported` indiquent une absence de mesure. `Pending` désigne la collecte en cours. `Complete`, `Partial` et `Failed` décrivent le résultat GPU indépendamment du rendu et du CPU. Une erreur de mapping ne supprime pas le profil CPU.
- Les ticks bruts du GPU ont leur propre origine. Seules les différences valides sont converties avec la période de la queue. Une durée invalide vaut `None`. Des passes peuvent se recouvrir et des scopes peuvent être imbriqués. Leur somme ne mesure ni l’intervalle couvert, ni le temps CPU, ni la latence de lecture. Le panneau affiche les durées individuelles. Les diagnostics et statistiques de rendu restent dans `FrameReport`.
