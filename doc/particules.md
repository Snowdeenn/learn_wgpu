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
use velum::particle::{self, EffectDescription, EmitterSettings};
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
let owner = particle::spawn_effect(description.clone(), [100.0, 50.0]);
// Conserver owner dans l'état de l'application ou dans le RenderData de la scène.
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

`spawn_effect` retourne un `OwnedResource<Id<EffectInstance>>`. Le propriétaire
garde l'instance inscrite dans le stockage global ; `owner.id()` donne un ID
copiable qui ne prolonge pas sa vie.

```rust
let owner = particle::spawn_effect(description.clone(), [10.0, 20.0]);
let id = owner.id();

// Retrait explicite par ID : true si l'instance existait encore.
let removed = particle::remove_effect(id);
assert!(removed);
assert!(!particle::remove_effect(id));
drop(owner); // Le retrait déjà effectué n'est pas répété.
```

Le retrait habituel consiste simplement à détruire le propriétaire. Avec un
champ `Option<OwnedResource<Id<EffectInstance>>>`, `self.current.take()` retire
l'effet. Lui affecter un nouveau propriétaire remplace et supprime l'ancien.
Pour plusieurs effets simultanés, conserver leurs propriétaires dans un `Vec`.
`owner.share()` permet une propriété partagée : l'effet est retiré au drop du
dernier clone, sauf retrait explicite préalable par ID.

Une émission terminée ne retire pas automatiquement l'instance du stockage,
même lorsque toutes ses particules sont mortes. L'application doit libérer le
propriétaire, par exemple après un délai connu pour un effet ponctuel. Il n'y a
actuellement ni interrogation publique du nombre de particules vivantes ou de
la fin d'émission, ni accès à l'instance par ID, ni commandes de
redémarrage, déplacement ou changement de paramètres via ce handle. Pour
rejouer un effet, retirer l'instance et en créer une nouvelle avec la même
`Arc<EffectDescription>`.

`particle::pause_effect(id)` suspend la simulation et la préparation de l'effet ;
ses dernières sorties préparées restent dessinables. `particle::resume_effect(id)`
reprend ces mises à jour. Un ID absent est ignoré.

Le stockage est global : désactiver une scène ne suspend pas ses particules.
Le drop de son `RenderData` les retire si celui-ci en conserve les propriétaires.

## Mettre à jour, préparer et dessiner

Dans la boucle de l'application, avant d'encoder les passes :

```rust
particle::update_effects(dt);        // Simulation CPU de toutes les instances inscrites.
particle::prepare_registered_effects(); // Extraction des sorties de rendu.
```

La préparation doit se faire une fois par image utile. Elle efface puis reconstruit
les sorties, sans avancer la simulation. Les visites suivantes réutilisent ces
sorties. Dans une `RenderOperation`, après avoir lié un pipeline de formes compatible :

```rust
let mut result = Ok(());
particle::for_each_prepared_effect(|output| {
    if result.is_ok() {
        result = velum::backend::shape::draw_all(output.shape(), pass);
    }
});
result?;
```

Pour les sprites, visiter `output.sprite()`, créer les batches avec
`backend::batch`, puis choisir le pipeline texture séparée/atlas ou texture array
selon le `Sprite` de chaque batch, avant `backend::draw`. Le banc de test fournit
ce chemin dans `src/scene/render.rs`, avec propagation des erreurs.

Pour utiliser les phases, convertir `output.shapes()` et `output.sprites()` en
`DrawCommand::shape` et `DrawCommand::sprite` avec les pipelines et clés de tri
voulus, puis exécuter la `RenderPhase` (voir [dessin](dessin.md)). Aucune de ces
sorties n'est ajoutée automatiquement aux phases ou aux passes.

La visite conserve le verrou d'écriture du stockage. Ne pas appeler
`spawn_effect`, `remove_effect`, `update_effects`, une autre visite, ni détruire un
propriétaire d'effet depuis ce callback : cela reprendrait le même verrou.
Reporter ces actions après la visite.

Pour une gestion locale, utiliser `EffectInstance::new(description, position)`,
puis `effect.update(dt)` et `effect.prepare()`. La référence retournée par
`prepare()` donne les sorties de cette instance. Ne pas appeler les fonctions
globales pour la piloter : elle n'est pas inscrite dans leur stockage. Ce chemin
permet aussi de suspendre sa simulation en omettant ses updates.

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
