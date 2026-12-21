# ScratchBuffer : sessions et workspaces sur Vec

Cette version implémente les fonctionnalités compatibles avec **un seul Vec<T>**,
sans unsafe, sans MaybeUninit, sans dépendance supplémentaire et sans allocation
par workspace. Le préfixe initialisé reste toujours possédé par le stockage.
Les capacités impossibles à représenter avec ce backend sont décrites dans
[scratch_backend_proposal.md](scratch_backend_proposal.md), sans code de backend
spécialisé et sans affaiblissement des invariants.

## Architecture et cycle de vie

```mermaid
flowchart TD
  V[validation : Nat / propositions / Proof] --> M[memory : budgets / régions / plans]
  M --> PP[PlanProof : T, plan, capacité]
  PP --> B[ScratchBuffer / VecStorage privé]
  B -->|begin ou begin_with| W[Session Writing : emprunt exclusif]
  W --> CP[Checkpoint / scope : restauration du préfixe]
  W --> PS[PlanScope : droits consommables]
  W --> E[ExactWorkspace Uninitialized]
  W --> BW[BoundedWorkspace : préfixe variable]
  W --> L[LinearWorkspace : budget symbolique restant]
  E -->|initialisation complète| I[InitializedWorkspace Initialized]
  BW -->|finish| PI[InitializedWorkspace PartiallyInitialized]
  L -->|finish si reste zéro| I
  W -->|finish consomme Writing| F[Session Finished : données initialisées]
  F -->|reset ou Drop| B
  W -->|Drop| B
```

Les champs des droits sont privés. Les traits d'exécution sont scellés. Un
`PlanScope` se consomme pour choisir une branche ou distribuer les droits de
ses enfants. Une preuve statique n'est jamais un droit d'emprunt duplicable.
`ExecutablePlan::EXECUTABLE` expose la condition de compatibilité du backend ;
`begin_with` en force effectivement la preuve, en plus de la preuve plan/budget.

`Session` possède temporairement un `&mut ScratchBuffer`. Les références et vues
empruntent ensuite la session ou le scope, jamais une allocation indépendante.
`finish` consomme Writing et produit Finished sans allocation. Les références
encore utilisées empêchent cette transition, le reset et une seconde session.
Finished ne permet plus d'acquérir de writers ; il expose seulement le préfixe
initialisé. Une session terminée peut donc contenir des résultats partiels.

## Utilisation simple et réutilisation entre frames

```rust
use velum::{ScratchBuffer, memory::*, validation::Const};
type Capacity = Elements<Const<4096>>;
type Frame = Requirement<Capacity>;
let mut scratch = ScratchBuffer::<String, Capacity>::try_new()?;
for frame in 0..3 {
    let mut session = scratch.begin::<Frame>();
    let mut visible = session.bounded::<Const<1024>>();
    for i in 0..10 {
        if i % 2 == 0 { visible.try_push(format!("frame {frame}: {i}"))?; }
    }
    visible.retain(|name| !name.is_empty());
    let data = visible.finish();
    assert_eq!(data.len(), 5);
    // Utiliser data ici ; ne pas conserver ses références après la session.
    let finished = session.finish();
    assert_eq!(finished.as_slice().len(), 5);
    finished.reset();
}
```

Les erreurs de construction sont des `TryReserveError`. Les erreurs d'écriture
sont des `CapacityError<T>`, qui conservent la valeur rejetée. Pour un `main`
retournant une erreur générique, adapter explicitement ces erreurs si nécessaire.

Une feuille `Requirement<Elements<N>>` autorise des acquisitions flexibles dans
son budget. Les tailles individuelles sont validées par CTFE ; l'espace encore
disponible dépend du préfixe déjà écrit et est vérifié à l'exécution.
`try_bounded` retourne `AcquireError`. `bounded`, `exact` et `linear` paniquent
si ce préfixe dynamique ne laisse plus la place demandée.
`Session::len/capacity/remaining` décrivent le budget du plan, pas la réserve
physique éventuellement supérieure du Vec.

## Modes de workspace et initialisation

- `BoundedWorkspace<N>` : `try_push`, `try_extend`, `try_extend_from_slice`,
  `retain`, introspection et accès au seul préfixe initialisé. La finalisation
  retourne `InitializedWorkspace<N, PartiallyInitialized>` : longueur <= N,
  éventuellement égale à N. Ce marqueur ne promet pas une longueur strictement
  inférieure à N.
- `ExactWorkspace<N, Uninitialized>` : aucune slice avant l'initialisation.
  `fill_with`, `from_array` et `fill_blocks<K>` construisent exactement N éléments
  puis retournent Initialized. La taille d'un tableau et la divisibilité par K
  sont prouvées statiquement. Zéro élément est admis ; zéro largeur de bloc est refusé.
- `LinearWorkspace<Remaining, Total>` : chaque `push` consomme le droit précédent
  et produit `Sub<Remaining, Const<1>>`. `push_block<K>` ne crée qu'un niveau
  supplémentaire d'expression pour K éléments. La transition réutilise Remaining,
  Budget, Requirement et Rebind. `finish` exige un reste nul ; `finish_partial`
  expose seulement le préfixe effectivement écrit.

```rust
let mut session = scratch.begin::<Frame>();
let a = session.exact::<Const<2>>().from_array([String::from("a"), String::from("b")]);
assert_eq!(a.len(), 2);
let b = session.linear::<Const<3>>()
    .push(String::from("c"))
    .push_block([String::from("d"), String::from("e")])
    .finish();
assert_eq!(b.len(), 3);
session.finish().reset();
```

Une extension par itérateur est **partielle** : les éléments acceptés restent
écrits, le premier élément refusé est retourné. Passer `&mut iterator` conserve
son suffixe non consommé. Une extension depuis une slice exige Clone ; un manque
de capacité est détecté avant tout clone. Une panique de Clone ou de l'itérateur
peut laisser un préfixe partiellement ajouté, toujours valide et possédé par Vec.
`retain` compacte en place et détruit les éléments supprimés, sans réallocation.

Une panique d'initialisation exacte ne fabrique pas un état Initialized : les
éléments déjà construits restent dans la longueur réelle du Vec et seront détruits
au nettoyage de la session, ou immédiatement au rollback d'un scope englobant.
Aucun chemin ne suppose T: Default/Clone/Copy, sauf le clonage explicite d'une slice.

## Plans et droits d'accès

Les sessions d'un plan composé passent par `run`, pas par une acquisition libre
qui contournerait la structure du plan. `run` exige un préfixe vide et nettoie sa
région à la sortie, y compris si le callback panique. Le callback ne peut pas
retourner une référence vers la région réutilisée (borne de durée de vie universelle).
Il peut retourner un résultat possédé ou une réduction numérique.

```rust
use velum::{ScratchBuffer, memory::*, validation::Const};
type C = Elements<Const<8>>;
type A = Requirement<Elements<Const<2>>>;
type B = Requirement<Elements<Const<3>>>;
type Plan = Sequential<Concurrent<A, B>, Either<A, B>>;
let mut scratch = ScratchBuffer::<usize, C>::new();
let mut session = scratch.begin::<Plan>();
let (sum, result) = session.run(|root| root.sequential(
    |coexisting| coexisting.concurrent(
        |i| i, |i| 10 + i,
        |left, right| left.iter().chain(right.iter()).sum::<usize>()),
    |choice| choice.right(|leaf| leaf.exact().fill_with(|i| i + 20).iter().sum::<usize>()),
));
assert_eq!((sum, result), (34, 63));
session.finish().reset();
```

- `Sequential::sequential` détruit la première région avant d'exécuter la seconde.
- `Either::left/right` consomme l'unique droit de choix ; les deux branches ne
  peuvent pas être acquises simultanément.
- `Concurrent::concurrent` initialise les deux empreintes **entièrement, dans
  l'ordre du préfixe**, puis fournit deux vues mutables disjointes au callback.
- `RepeatSequential::repeat` réutilise la région entre les itérations et la détruit
  après chaque callback ; zéro répétition n'appelle aucun callback.
- `RepeatConcurrent::concurrent` initialise toutes les répétitions puis visite
  chaque région. `all_concurrent` expose leur empreinte entière initialisée pour
  permettre le découpage et un traitement réellement parallèle.
- `Empty` est une feuille de zéro élément.
- Un `RegionPair` en éléments est exécutable si ses deux régions sont adjacentes,
  sans trou et couvrent un préfixe commençant à zéro, dans l'un ou l'autre ordre
  de déclaration. `regions` les initialise dans l'ordre physique et restitue les
  vues dans l'ordre déclaré. Les plans déclaratifs avec trous restent valides en
  tant que descriptions, mais sont refusés à `begin` pour ce backend.

Les générateurs remplissent de vraies données. Ils ne servent pas à produire des
valeurs artificielles de T pour masquer un trou ou une région non initialisée.
Les workspaces concurrents de longueur variable indépendamment initialisés ne
sont donc **pas** implémentés. Les enfants d'une composition Concurrent sont
traités comme leurs empreintes entièrement initialisées ; les sous-plans qui
nécessitent un cycle d'écriture distinct ne s'exécutent pas indépendamment sur
ces vues. Les traitements de leurs régions déjà initialisées restent possibles.

## Scopes, checkpoints et récupération après oubli

Les feuilles flexibles proposent `scope` et `checkpoint`. Le checkpoint est un
droit linéaire empruntant la session, pas un entier réutilisable dans une autre
session. Il mémorise uniquement la longueur du préfixe.

```rust
let mut session = scratch.begin::<Frame>();
session.scope(|scope| {
    let temporary = scope.exact::<Const<2>>().from_array([String::from("x"), String::from("y")]);
    assert_eq!(temporary.len(), 2);
}); // truncate : les deux chaînes sont détruites, l'allocation reste.
let mut checkpoint = session.checkpoint();
checkpoint.bounded::<Const<1>>().try_push(String::from("committed")).unwrap();
checkpoint.commit(); // Conserver ces éléments dans le préfixe parent.
session.finish().reset();
```

`rollback` ou Drop restaure le préfixe par truncate. `commit` consomme le
checkpoint et conserve les ajouts. Aucune opération ne restaure arbitrairement
les mutations de valeurs préexistantes. Les emprunts vivants empêchent rollback,
commit, reset et réutilisation des régions concernées.

Le Drop d'un writer ne détruit pas ses valeurs : Vec reste leur propriétaire
jusqu'au reset/session Drop/scope rollback. Cela permet de conserver des résultats
après la finalisation du workspace, sans dépendre de son destructeur pour la sécurité.
`mem::forget` d'un writer ou checkpoint conserve donc un préfixe cohérent ; les
réservations non écrites n'existent plus comme droits accessibles. `mem::forget`
d'une session laisse les éléments dans ScratchBuffer. Le prochain `begin` ou
`reset` les détruit ; le Drop du buffer reste également propriétaire de ces éléments.
Aucun drapeau bloquant ni allocation de récupération n'est nécessaire.

`finish` conserve les résultats et interdit l'écriture ; `Finished::reset` et
Drop nettoient. `ScratchBuffer::clear/reset` ont actuellement la même sémantique
sur les données : détruire le préfixe et conserver l'allocation. Ces méthodes
requièrent `&mut ScratchBuffer` et ne peuvent pas coexister avec une session empruntée.

Si un destructeur panique, les garanties de Vec et de ses slices maintiennent la
sécurité mémoire, mais l'API ne promet pas la restitution de toutes les ressources
externes. Une seconde panique pendant le déroulement de pile peut terminer le
processus. Aucun élément non initialisé n'est détruit par ScratchBuffer.

## Accès, blocs et parallélisme

Les vues exposent `as_slice/as_mut_slice`, `get/get_mut`, `iter/iter_mut`,
`chunks/chunks_mut`, `split_at/split_at_mut`, `split_static<N>`, `as_chunks<K>` et
`as_chunks_mut<K>`. Seul le préfixe initialisé est visible.
`split_static` prouve la limite statique et vérifie aussi la longueur effective
pour une vue partielle. `exact_blocks_mut<K>` exige une vue Initialized et une
preuve de divisibilité. Les vues partielles retournent explicitement le reste.

`partition_mut<K>` distribue K slices équilibrées, éventuellement vides, sans
allocation auxiliaire. La largeur K non nulle est prouvée statiquement ; le reste
est distribué aux premières partitions. `partition_exact_mut<K>` ajoute une preuve
Partitionable sur la longueur exacte. Des partitions de tailles différentes
s'obtiennent aussi par split_static ou split_at_mut.

```rust
let mut scratch = ScratchBuffer::<usize, Elements<Const<8>>>::new();
let mut session = scratch.begin::<Requirement<Elements<Const<8>>>>();
let mut view = session.exact::<Const<8>>().fill_with(|i| i);
std::thread::scope(|scope| {
    for partition in view.partition_exact_mut::<4>() {
        scope.spawn(move || { for x in partition { *x += 1; } });
    }
});
assert_eq!(view.as_slice(), &[1,2,3,4,5,6,7,8]);
session.finish().reset();
```

La réduction peut utiliser iter/sum/fold dans le callback ; la fusion d'ajouts
possédés utilise try_extend. La compaction du préfixe utilise retain. La collecte
parallèle de résultats indépendants non initialisés nécessite un autre backend.
Aucun Send/Sync manuel, thread pool, Arc/Mutex ou dépendance SIMD n'est introduit.
Les auto-traits découlent du stockage et des références à T, pas d'un état décoratif.

Un bloc `[T;K]` n'a que l'alignement naturel de T. Il ne garantit pas celui d'une
instruction SIMD ni d'une cache line. La contrainte déclarative configurable
`AlignedLayout<L, Const<CacheLineBytes>>` peut exprimer un besoin futur ; le backend
Vec ne prétend pas réaliser une séparation physique par cache lines ou un padding
entre workspaces. Il n'y a pas de valeur universelle supposée pour leur taille.

## Non-réallocation et métriques

La seule réserve est effectuée à la construction. Chaque push vérifie la limite
logique du writer puis la capacité physique avant d'appeler Vec::push. Les seules
autres mutations sont truncate, clear, retain et des accès par slices ; aucune
n'augmente la capacité. Les transitions déplacent des références et métadonnées.
Les partitions utilisent des tableaux sur la pile, dont la taille dépend de K.
Aucune métadonnée de session/workspace ne possède d'allocation auxiliaire.
Les allocations internes de T, des closures, itérateurs ou threads externes ne
font pas partie de cette garantie.

La feature **scratch-metrics**, désactivée par défaut, ajoute des compteurs
saturants : sessions, nettoyages clear achevés (dont les nettoyages automatiques),
pic de longueur globale, valeurs écrites et rejets dynamiques. Sans la feature,
les champs et mises à jour sont absents à la compilation. Aucun compteur atomique
n'est nécessaire car le writer possède un accès exclusif ; les traitements sur
slices parallèles ne modifient pas les longueurs et n'instrumentent pas leurs valeurs.

## Validation et limites de Rust stable

| Garantie | Mécanisme |
|---|---|
| Plan/budget/type/backend compatibles | PlanProof + preuve ExecutionValid à begin |
| Tailles exactes, blocs, budgets linéaires | Nat, Remaining, propositions et CTFE effectif |
| Absence de doubles droits ou de références échappées | Consommation, &mut, durées de vie universelles |
| Longueurs dynamiques et espace encore disponible | Contrôles runtime du préfixe |
| Non-réallocation | Réserve initiale, push gardé, encapsulation du Vec |
| Destruction des valeurs construites | Propriété centrale Vec, scopes/RAII/truncate |
| Réussite d'allocation | Résultat runtime, jamais déduit d'une preuve statique |

Une simple déclaration de type n'évalue pas ses constantes. Les validations
numériques apparaissent parfois à la monomorphisation/génération de code ; un
cargo check réussi n'est pas une validation complète. Les suites trybuild ont
un cas pass pour forcer la génération de code des fonctions génériques.
Une chaîne linéaire de k push génère k niveaux de Sub et k monomorphisations ;
les diagnostics et temps de compilation peuvent croître fortement. Les blocs
réduisent cette profondeur ; aucun calcul générique nightly n'est employé.

## Fichiers et vérifications

Modifiés : `scratch/mod.rs`, `scratch/storage.rs`, `velum/Cargo.toml`
(feature optionnelle et benchmark), `doc/static_memory.md`, ainsi que le diagnostic
`tests/infrastructure/fail/forge_proof.stderr` (marqueur interne non propriétaire).
Créés : `scratch/{state,error,workspace,session,plan}.rs`,
`tests/scratch_runtime.rs`, `tests/scratch_ui/{pass,fail}/*`,
`benches/scratch.rs`, ce rapport et la proposition de backend spécialisé.
Les autres changements déjà présents dans le workspace sont conservés.

```sh
cargo test -p velum --lib --test scratch --test scratch_runtime --locked --offline
cargo test -p velum --test scratch_runtime --features scratch-metrics --locked --offline
```

Les tests couvrent les paniques, destructeurs, ZST avec Drop, oublis, préfixes
partiels, compaction, réutilisation, plans, branches, répétitions, régions dans
les deux ordres, partitions parallèles et toutes les petites longueurs de 0 à 8.
Les tests de compilation vérifient les emprunts, typestates, budgets linéaires,
largeurs et divisibilités, plans avec trous et non-Send. Miri n'est pas exécuté :
son composant n'est pas installé dans cet environnement.

## Benchmarks

Voir `benches/scratch.rs`. Aucun framework supplémentaire n'est requis :

```sh
cargo bench -p velum --bench scratch --locked
# Compilation isolée des sources CPU réelles, sans construire les dépendances GPU :
rustc --edition=2024 -O velum/benches/scratch.rs -o /tmp/velum-scratch-bench
SCRATCH_BENCH_ITERS=10000 /tmp/velum-scratch-bench
```

Ce sont des microbenchmarks exploratoires, pas une comparaison universelle :
256 usize, générateurs simples, un seul échantillon, affinité/fréquence non fixées.
Les capacités statiques et générateurs exacts offrent des possibilités d'optimisation
qui diffèrent de la boucle dynamique Vec. Les threads incluent leur création et
leur destruction. Les mesures n'isolent ni les performances GPU ni celles de T
complexes. Le stockage principal conserve sa capacité ; aucun comptage global
d'allocations n'est instrumenté (un allocateur de comptage demanderait du unsafe).
La taille du binaire comprend std et le harness ; elle n'isole pas le code généré
du seul ScratchBuffer. Le temps de compilation isolé exclut les dépendances de Velum.

### Résultats vérifiés

- Bibliothèque : **175 tests réussis, 3 ignorés**, aucun échec.
- Intégration de construction : **7 tests réussis**.
- Sessions et workspaces : **17 tests réussis** par défaut, **18** avec
  `scratch-metrics`, dont la suite de compilation (26 cas négatifs et 1 valide).
- Les suites antérieures validation, memory et infrastructure passent aussi.
- Diagnostics négatifs relus : emprunts/états invalides ou erreurs CTFE attendues,
  sans erreurs d'import masquant la garantie testée.
- Formatage, `git diff --check` et compilation du benchmark via Cargo passent.

Mesure CPU isolée : rustc 1.100.0, LLVM 23.1.5, x86_64 Linux, Intel Pentium Gold
8505, 6 processeurs logiques visibles, `rustc -O`, métriques désactivées.
10 000 itérations par cas, 100 pour les threads ; un seul échantillon, sans
contrôle de fréquence, d'affinité ou d'activité système.

| Cas | ns / itération |
|---|---:|
| Vec créé à chaque itération | 69,2 |
| Vec préalloué réutilisé | 35,6 |
| BoundedWorkspace, écritures unitaires | 138,5 |
| ExactWorkspace, générateur | 35,4 |
| LinearWorkspace, bloc de 256 éléments | 69,0 |
| Filtrage / compaction bornée | 88,0 |
| Traitement en blocs contigus | 139,8 |
| Quatre threads scoped, création comprise | 71 725,1 |

Le mode borné unitaire a ici un coût supérieur au Vec préalloué ; aucune
optimisation unsafe n'a été ajoutée pour masquer ce résultat. Ces chiffres
mesurent des chemins et des possibilités d'optimisation différents, pas une
promesse de supériorité globale.

Compilation CPU isolée du benchmark : **0,45 s**, mémoire maximale rapportée
**151 952 Kio**. Binaire ELF non dépouillé : **4 589 528 octets**, std et code de
mesure inclus. Ce n'est ni le coût incrémental d'un build complet de Velum, ni une
mesure isolée de la taille des monomorphisations ScratchBuffer.
