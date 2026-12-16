# Particules

Le moteur de particules simule sur CPU des instances en 2D, puis extrait des
formes ou des sprites pour le rendu. Les durées sont en secondes, les angles en
radians. Un effet de particules (`particle::EffectInstance`) est distinct d'un
effet de post-traitement (`effects::RenderEffect`) : il ne crée pas de passe et
ne s'ajoute pas automatiquement au `SceneRenderer`.

## Description et instance

Une `EffectDescription` décrit l'émetteur et trois listes de modules exécutés
dans leur ordre d'insertion :

| Liste | Quand | Rôle |
| --- | --- | --- |
| `init_modules` | À la naissance de chaque particule | Position locale, durée de vie, vitesse, couleur… |
| `update_modules` | À chaque `update(dt)`, y compris pour les nouvelles particules | Âge, forces, mouvement, animation… |
| `render_modules` | À chaque `prepare()` | Conversion des particules vivantes en instances dessinables |

La description se partage avec `Arc<EffectDescription>`. Chaque instance possède
son émetteur, ses particules et ses historiques de traînée. Les modules de la
description sont partagés : leur état mutable éventuel ne devient pas un état
propre à chaque instance.

L'[exemple compilé](examples/particules.rs) construit une explosion avec les
modules intégrés. Il reçoit un propriétaire partagé de mesh et le conserve avec
`RenderModuleExt::with_resource`. Le mesh doit correspondre à la géométrie voulue ;
le champ `indices` de `RenderShape` n'est actuellement pas utilisé par son
extraction, qui transmet l'ID du mesh au rendu.

```rust
use std::sync::Arc;
use velum::particle::{self, EffectDescription, EmitterSettings, ParticleSystem};
use velum::particle::modules::*;

// mesh : SharedResource<Id<MeshResource>>, créé par l'hôte.
let description = Arc::new(EffectDescription {
    emitter: EmitterSettings::once(100),
    init_modules: vec![
        Box::new(RandomLifetime { min: 0.5, max: 1.5 }),
        Box::new(InitVelocity { min: -40.0, max: 40.0 }),
        Box::new(InitScale { min: 2.0, max: 4.0 }),
    ],
    update_modules: vec![
        Box::new(UpdateAge),
        Box::new(Gravity { acceleration: [0.0, -30.0] }),
        Box::new(IntegratePosition),
    ],
    render_modules: vec![Box::new(
        RenderShape { mesh: mesh.id(), indices: 0..6 }.with_resource(mesh)
    )],
});
let mut system = ParticleSystem::default();
let fire = particle::spawn_effect(&mut system, description.clone(), [100.0, 50.0]);
// Conserver fire dans l’état de l’application pour maintenir l’effet vivant.
```

La couleur initiale vaut blanc, l'échelle vaut `[1.0; 2]` et l'âge vaut zéro.
La durée de vie vaut zéro par défaut : ajouter `RandomLifetime` avec une durée
positive pour éviter une suppression immédiate. Ajouter `UpdateAge` pour que les
particules vieillissent et meurent. `InitAge` est disponible mais le moteur remet
déjà l'âge à zéro à la naissance.

Les positions initialisées sont locales ; la position passée à `spawn_effect`
est ajoutée après tous les modules d'initialisation. Les forces de mise à jour
travaillent ensuite sur les positions monde. L'effet n'est pas un parent mobile
qui déplacerait automatiquement les particules déjà émises.

## Choisir l'émission

| Construction | Comportement |
| --- | --- |
| `EmitterSettings::once(100)` | Une émission de 100 au premier update valide, même avec `dt == 0` |
| `EmitterSettings::burst(100, 2.0)` | Une émission au premier update, puis des cycles de 2 secondes |
| `EmitterSettings::continuous(100)` | 100 émissions réparties sur chaque seconde |
| `.with_cycles(3)` | Limite l'émetteur à trois cycles |
| `.with_period(2.0)` | Modifie la période du cycle ; pour `continuous`, l'émission reste répartie sur sa première seconde |

`count` est aussi la capacité maximale de particules vivantes de l'instance.
Les demandes qui dépassent les places libres sont perdues. Les naissances sont
traitées avant la mise à jour et la suppression des particules expirées : les
places libérées pendant cet update ne servent donc qu'aux updates suivants.
Une grosse valeur de `dt` peut traverser plusieurs cycles ; toutes les particules
créées reçoivent ensuite ce même `dt` de simulation.

Utiliser des périodes finies et positives pour les répétitions. Une période
nulle avec une émission instantanée signifie un cycle par update. Une période
négative ou inférieure à la durée d'émission empêche l'émission ; pour
`continuous`, cette durée est une seconde. Un `dt` négatif ou non fini est ignoré.

## Utiliser les modules intégrés

Tous ces types sont accessibles par `velum::particle::modules::*`.

| Besoin | Modules et paramètres principaux |
| --- | --- |
| Durée de vie | `RandomLifetime { min, max }`, `InitAge`, `UpdateAge` |
| Position de départ | `InitPosition { shape, region }` : `PositionShape::Point`, `Circle` ou `Rectangle` ; `SpawnRegion::Volume` ou `Surface` |
| Vitesse de départ | `InitVelocity { min, max }` tire chaque composante ; `ConeVelocity { direction, spread, min_speed, max_speed }` utilise un angle et un demi-angle ; `RadialVelocity { center, min_speed, max_speed }` lit la position locale |
| Couleur et taille | `InitColor { min, max }` utilise les mêmes bornes scalaires pour tirer chaque canal RGBA ; `InitScale { min, max }` tire chaque composante |
| Rotation | `InitRotation { min, max }`, `InitAngularVelocity { min, max }`, `IntegrateRotation` |
| Forces | `Gravity { acceleration }`, `Drag { coefficient }`, `Attractor { point, strength }`, `NoiseForce { strength, frequency, seed }` |
| Déplacement | `IntegratePosition` applique `position += velocity * dt` |
| Collision | `PlaneCollision { point, normal, restitution, friction }` : droite en 2D, normale vers le côté autorisé |
| Courbes | `ColorOverLifetime { start, end }`, `ScaleOverLifetime { start, end }` interpolent des valeurs absolues selon l'âge relatif |
| Variation de taille | `UpdateScale { rate }` ajoute `rate * dt` |
| Formes et sprites | `RenderShape { mesh, indices }`, `RenderSprite { texture, indices }` |
| Animation | `RenderAnimatedSprite { texture, indices, layers }` parcourt une plage de couches de texture array pendant la vie |
| Traînée | `RenderTrail { texture, indices, max_points, width }` produit des segments entre positions successives |

Ordre conseillé : position puis vitesse radiale à l'initialisation ; `UpdateAge`,
forces, `IntegratePosition`, collision, `IntegrateRotation`, puis courbes dans
les updates. Les courbes remplacent la couleur ou la taille initiale, elles ne
les multiplient pas. La direction de la gravité dépend de ton repère.

Les anciens `InitPos`, `InitAccel` et `UpdatePos` restent disponibles.
`UpdatePos` utilise le canal scalaire `accel` comme multiplicateur ; ne pas le
cumuler avec `IntegratePosition` pour un même déplacement.

Pour afficher la rotation avec les rendus classiques, envelopper le module :

```rust
Box::new(WithRotation(RenderSprite { texture, indices: 0..6 }))
```

`WithRotation` suppose une instance dessinée par particule ; ne pas envelopper
`RenderTrail`. `RenderAnimatedSprite` gère déjà la rotation. Sa plage `layers`
est exclusive à droite, doit rester dans les couches valides et ne produit rien
si elle est vide. `RenderTrail` attend une texture séparée et un rectangle
unitaire centré. Son historique est propre à chaque instance, limité à
`max_points` et supprimé à la mort de la particule ; `prepare()` ne le fait pas
avancer. Il faut au moins deux points pour un segment.

Un ID de mesh ou de texture ne garde pas la ressource vivante. Conserver son
propriétaire dans l'application, ou utiliser `.with_resource(owner.share())`
sur le module de rendu. Si plusieurs descriptions utilisent la même ressource,
cloner le `SharedResource`.

## Créer et gérer un effet via son handle

`create_effect(description, position)` retourne un `ParticleEffect` autonome.
Le handle possède une `Arc<Mutex<EffectInstance>>` privée ; `clone()` partage la
même simulation. Le dernier handle fort détruit l'effet et libère ses ressources.
Il n'existe plus d'arène globale, d'ID d'effet ni de `OwnedResource` de particules.

```rust
let fire = particle::create_effect(description.clone(), [10.0, 20.0]);
let shared = fire.clone();
particle::pause_effect(&fire);
particle::move_effect(&shared, [200.0, 300.0]);
assert!(!particle::effect_state(&fire).active);
particle::resume_effect(&fire);
particle::update_effect(&fire, dt);
particle::prepare_effect(&fire);
particle::with_prepared_effect(&fire, |output| {
    // Utiliser output.shapes() et output.sprites().
});
drop(shared); // fire garde l'effet vivant.
```

`effect_state` renvoie une copie de `active`, `position` et `alive_count`, sans
exposer le verrou. `move_effect` déplace uniquement les prochaines naissances,
pas les particules déjà émises. La pause suspend simulation et préparation ;
le dernier résultat préparé reste visitable et dessinable. Une émission terminée
ne détruit pas l'effet : libérer ses handles lorsqu'il n'est plus nécessaire.
Pour le rejouer, créer une nouvelle instance avec la même description.

## Regrouper les effets dans une scène

`ParticleSystem` ne conserve que des références faibles. L'application doit donc
conserver les handles forts dans ses ressources, son état ou le `RenderData`.
Un `Option<ParticleEffect>` convient pour un effet, un `Vec<ParticleEffect>` pour
plusieurs. Remplacer ou vider ces champs libère les anciens propriétaires.

```rust
let mut system = ParticleSystem::default();
let fire = particle::spawn_effect(&mut system, description.clone(), [100.0, 200.0]);
let particles_id = scene.data.insert(system);
// Conserver fire dans l'état de l'application.
let system = scene.data.get_mut(particles_id).unwrap();
particle::update_effects(system, dt);
particle::prepare_effects(system);
```

`spawn_effect` crée puis enregistre l'effet. `register_effect(&mut system, &fire)`
retourne `false` si l'effet est déjà enregistré dans ce système ou dans un autre
système vivant. Un jeton `Arc<()>` privé au système, référencé faiblement depuis
l'instance, garantit cette appartenance exclusive sans registre global.
`unregister_effect(&mut system, &fire)` retourne si l'effet appartenait au système
et le détache sans le détruire. Il peut alors rejoindre un autre système.
Détruire le système libère également cette appartenance, sans détruire les effets.
Les entrées faibles expirées sont nettoyées à chaque opération collective,
y compris les inscriptions et désinscriptions.

L'application choisit quand simuler et préparer chaque système. Désactiver une
scène ne déclenche aucune action implicite. Ne pas appeler aussi `update_effect`
sur un effet déjà simulé collectivement pendant la même étape : cela le ferait
avancer une seconde fois. Aucun ordonnanceur ni dédoublonnage temporel n'est ajouté.

## Mettre à jour, préparer et dessiner

La préparation efface puis reconstruit les sorties sans avancer la simulation.
La faire une fois par image utile ; les visites suivantes réutilisent ces sorties.
Une opération de rendu conserve un `RenderDataId<ParticleSystem>` et récupère le
système avec `frame.require_mut(this.system)?`. Elle ne lance pas sa simulation
ou sa préparation. Exemple de soumission dans cette opération :

```rust
let system = frame.require_mut(this.system)?;
let mut result = Ok(());
particle::for_each_prepared_effect(system, |output| {
    if result.is_ok() {
        result = backend::instances::submit_with(output.shapes(), binding.clone(), &mut phase, |instance| {
            let mut object = backend::RenderObject::new(instance.geometry.clone(), material.clone());
            object.sort_key.depth = instance.render.depth;
            Ok(object)
        });
    }
});
result?;
phase.execute(pass)?;
```

Pour les sprites, `standard::submit_sprites` adapte `output.sprites()` avec la
texture et le matériau appropriés. Aucune sortie n'est automatiquement ajoutée
à une phase ou à une passe. Les effets suspendus participent toujours à la visite.

Le verrou est pris une seule fois par effet et par traitement, jamais par
particule. Un `Mutex` est utilisé plutôt qu'un `RwLock`, car simulation,
préparation et extraction des sorties sont mutables ; la consultation d'état est
une courte copie. Les tableaux de particules et les traits `Send + Sync` des
modules sont conservés pour permettre SIMD et simulation parallèle par effet.

Les callbacks de `with_prepared_effect` et `for_each_prepared_effect` s'exécutent
sans verrou de simulation : la sortie est temporairement extraite sans copie
ni allocation, puis restaurée par RAII, même lors d'une panique du callback.
Ils peuvent contrôler l'effet et consulter son état. Une visite imbriquée ou
concurrente saute une sortie déjà empruntée. Une nouvelle préparation pendant
la visite produit une nouvelle sortie qui a priorité sur celle restituée ; les
modifications de l'ancienne sortie sont alors abandonnées. Le cycle habituel
reste simulation, préparation, puis visites, sans chevauchement sur le même effet.
Les modules init/update/render s'exécutent sous le verrou de leur effet et ne
doivent pas rappeler l'API du même effet.

`EffectInstance::new`, `update` et `prepare` restent disponibles pour les usages
bas niveau sans handle. Les fonctions libres sont le chemin normal pour les
effets autonomes et les systèmes.

## Ajouter un module personnalisé

Les traits `InitModule`, `UpdateModule` et `RenderModule` sont publics.
`Access` et `ParticleView` sont réexportés par `velum::particle` : une
application externe peut donc implémenter ses propres modules d’initialisation
et de simulation sans modifier Velum. Exemple de force personnalisée :

```rust
use velum::particle::{Access, ParticleView};
use velum::particle::modules::{ParticleMask, UpdateModule};

pub struct Wind {
    pub acceleration: [f32; 2],
}

impl UpdateModule for Wind {
    fn read_mask(&self) -> u32 { 0 }
    fn write_mask(&self) -> u32 { ParticleMask::VELOCITY }

    fn update(&self, view: ParticleView<'_>, dt: f32) {
        let Some(Access::Write(velocities)) = view.velocity else {
            unreachable!("Le masque doit demander velocity en écriture");
        };
        for velocity in velocities {
            velocity[0] += self.acceleration[0] * dt;
            velocity[1] += self.acceleration[1] * dt;
        }
    }
}
```

L’application peut insérer `Box::new(Wind { acceleration: [15.0, 0.0] })`
dans `update_modules`, avant `IntegratePosition`. Aucun registre de modules
n’est nécessaire. Un exemple compilé figure dans
[`examples/module_particules.rs`](examples/module_particules.rs).

Les masques sont combinables avec `|` : `POSITION`, `SCALE`, `VELOCITY`, `ACCEL`,
`LIFETIME`, `CURR_LIFETIME`, `COLOR`, `ROTATION`, `ANGULAR_VELOCITY`, `TRAIL`.
Un canal absent des masques vaut `None` dans la vue. Un canal en écriture fournit
`Access::Write`, qui permet aussi de lire sa valeur ; il n'est pas nécessaire de
le déclarer en lecture. Si les deux masques le mentionnent, l'écriture prime.
Les slices couvrent seulement les naissances pour un module init, et toutes les
particules vivantes pour les updates et le rendu.

Pour un module d'initialisation, implémenter `write_mask` et `init(view)` ;
`read_mask` vaut zéro par défaut. Pour un module de rendu, implémenter
`read_mask` et `prepare(view, output)` ; les canaux sont fournis en lecture.
L'ajout de nouvelles instances dans `RenderModuleOutput` utilise aujourd'hui
ses champs privés `shape` et `sprite`, accessibles depuis les sous-modules de
`modules`. Les accesseurs publics exposent des slices, sans permettre d’ajouter
des instances : un nouvel extracteur de rendu nécessite donc encore une
modification interne. Cette limite ne concerne pas les modules init/update. Un rendu qui demande un historique doit aussi définir
`trail_capacity()` ; sans cela le moteur n'enregistre pas de positions.

Les traits exigent `Send + Sync` et reçoivent `&self`. Conserver les paramètres
du module dans la description ; ne pas supposer qu'un champ du module sera
indépendant entre deux instances partageant cette description. Les indices de
particules ne sont pas stables : à la mort, la dernière particule vivante prend
la place libérée. Tout nouveau canal par particule demande donc aussi une
adaptation de `ParticleData`, de son initialisation et de sa compaction.
