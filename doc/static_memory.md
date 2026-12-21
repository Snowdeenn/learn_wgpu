# Infrastructure mémoire statique et construction du ScratchBuffer

> L’API de sessions et workspaces qui prolonge cette couche est documentée dans
> [scratch_runtime.md](scratch_runtime.md).

L'API publique est disponible dans `velum::validation`, `velum::memory` et
`velum::ScratchBuffer`. Les fichiers restent dans l'arborescence existante
`src/collections` ; les dépendances des modules mémoire passent exclusivement
par `crate::validation`, jamais par un conteneur ou le backend graphique.

```mermaid
flowchart TD
  V[validation : Nat, arithmétique, propositions, Proof] --> Q[memory : Quantity, conversions, opérations]
  Q --> B[Budget et Requirement]
  Q --> A[Alignements et layouts CPU]
  A --> R[Régions déclaratives]
  B --> P[Algèbre des plans]
  R --> P
  P --> VP[ValidatedPlan : plan et budget]
  VP --> BP[PlanProof : type, plan, capacité]
  BP --> S[ScratchBuffer]
  A --> S
  S --> VS[VecStorage privé]
```

## Unités et budgets

`Quantity::Rebind<N>` conserve l'unité et remplace exactement la magnitude, sans
évaluation. Les opérations `QAdd`, `QSub`, `QMin`, `QMax`, `Scale` et `Divide`
produisent des quantités symboliques. `Compare` expose la proposition `<=` ; les
six comparaisons génériques de validation restent utilisables sur les magnitudes.
Les offsets peuvent recevoir une taille ; leur différence positive produit une
taille. Additionner deux offsets, scaler un alignement ou mélanger octets et
éléments n'a pas d'implémentation.

`Budget` et `Requirement` n'acceptent que des comptes en octets ou éléments.
`FitsIn::verify`, `Remaining::remaining` et les constructeurs forcent CTFE.
`AddRequirement`, `MinRequirement`, `MaxRequirement`, `ScaleRequirement` et les
politiques `ConvertBytes/Floor/Ceil/Exact` conservent les expressions et unités.
Un reste budgétaire n'est ni un reçu de consommation ni une permission d'accès.

```rust
use velum::{memory::*, validation::Const};
type Capacity = Budget<Elements<Const<4096>>>;
type Required = Requirement<Elements<Const<1024>>>;
type Rest = <Capacity as Remaining<Required>>::Output;
let _ = <Capacity as Remaining<Required>>::remaining();
// Rest = Budget<Elements<Sub<Const<4096>, Const<1024>>>>.
```

## Alignements, layouts et régions

Les alignements d'allocation sont non nuls et puissances de deux.
`NaturalAlignment`, `CombinedAlignment`, `AlignedOffset`, `AlignedDownOffset`
et `PaddingFor` déclarent des expressions. Une combinaison vérifie chacun de
ses alignements ; un alignement invalide ne peut pas être masqué par un maximum.
`Alignment<N>` seul reste une quantité dimensionnelle, pas une preuve.

`MemoryLayout` est scellé. `TypeLayout` et `ArrayLayout` suivent le layout CPU
Rust. `AlignedLayout<L,A>` demande un alignement au moins égal à celui de L.
`Size` désigne la taille utile, `Occupied` inclut le padding final ; le stride
d'un tableau est celui de son élément, celui d'un `AlignedLayout` est celui du
bloc entier enveloppé. `Count` conserve le nombre d'éléments du layout enveloppé.
`ValidLayout` applique `core::alloc::Layout::from_size_align`, donc aussi la limite
de taille arrondie à `isize::MAX`. Les ZST et tailles nulles sont admis.
Aucun de ces layouts ne décrit WGSL, un buffer uniforme ou une sérialisation.

`ByteRegion`, `ElementRegion`, `RegionLayout`, `Shift`, `Contains`, `Within`,
`Overlaps`, `Disjoint`, `ValidRegion`, `ValidOffset` et `Partitionable` décrivent
les intervalles semi-ouverts. Une région vide ne chevauche aucune région ; deux
régions adjacentes sont disjointes. L'alignement du début est requis même pour une
région vide. Les régions n'ont ni pointeur, ni référence, ni allocation.
Les prédicats gardent explicitement les divisions et les bornes calculées avec
`checked_add`. Une expression Nat déjà invalide peut toutefois échouer à CTFE
avant qu'un prédicat produise un booléen : ce n'est pas une valeur numérique valide.

## Plans

`Requirement<Q>` est un plan élémentaire. `Sequential` et `Either` prennent le
maximum et permettent la réutilisation complète ; `Concurrent` juxtapose les
besoins, avec padding avant la seconde région. Répéter séquentiellement réutilise
le besoin ; zéro répétition donne zéro. Répéter concurremment multiplie le stride.
Les enfants d'une répétition restent des déclarations qui doivent être valides.

Les plans en éléments ont un alignement de 1 en unités d'éléments ; le type T
et son alignement naturel sont liés ultérieurement par la preuve du backend.
Pour les plans en octets, les offsets, paddings et alignements sont en octets.
`LayoutPlan<L>` décrit un layout CPU ; `RegionPair<A,B>` exige deux régions
valides et disjointes. `MemoryPlan::Regions` expose un arbre de descriptions :
`Reused`, `Placed`, `Repeated` ou des régions élémentaires, sans liste runtime.
`PlanStride` et `PlanLayout` donnent l'empreinte arrondie d'un plan en octets ;
`HomogeneousLayout<T,P>` lie un compte d'éléments au layout de T.

`ValidatePlan<Budget<Q>>::validate_plan()` produit `ValidatedPlan<P,B>` après une
preuve effective. La validation couvre dimensions, validité des enfants, layout
pour les plans en octets, régions explicites, alignements et budget global en
incluant le padding final. Les calculs arithmétiques vérifiés rejettent les
débordements. Des chevauchements sont permis uniquement par les compositions qui
annoncent la réutilisation (`Sequential`/`Either`), jamais par `RegionPair`.
La validité s'applique à ces constructeurs scellés ; il n'y a pas d'importateur de
plans arbitraires ni de moteur d'exécution.

## Construction

```rust
use velum::{ScratchBuffer, memory::*, validation::Const};
type Capacity = Elements<Const<4096>>;
type Culling = Requirement<Elements<Const<1024>>>;
type Batching = Requirement<Elements<Const<512>>>;
type Sorting = Requirement<Elements<Const<2048>>>;
type FramePlan = Sequential<Concurrent<Culling, Batching>, Sorting>;
let scratch = ScratchBuffer::<u32, Capacity>::try_new_for::<FramePlan>()?;
assert_eq!(scratch.capacity(), 4096);
assert_eq!(scratch.len(), 0);
# Ok::<(), std::collections::TryReserveError>(())
```

`try_new` effectue la preuve du layout d'allocation puis un seul
`Vec::try_reserve_exact`. `new` panique si cette tentative retourne une erreur.
Aucun élément n'est initialisé et T n'a besoin ni de Default, ni de Clone, ni de
Copy. Le backend privé possède exclusivement un Vec et ne l'expose jamais.

`PlanProof<T,P,C>::new()` est lié à T, P et **Budget<C>**. Il valide le plan, son
budget et les layouts de la capacité et du besoin pour T. `try_new_with` exige
exactement ce type de preuve. Les champs privés et traits scellés empêchent de
forger ces preuves via l'API sûre. Une simple implémentation de trait ne valide rien.

Le ScratchBuffer accepte exclusivement les capacités et plans en éléments.
Les capacités en octets doivent d'abord choisir explicitement une conversion :

```rust
use velum::{ScratchBuffer, memory::*, validation::Const};
type Capacity = <Bytes<Const<17>> as ToElementsFloor<u32>>::Output;
let scratch = ScratchBuffer::<u32, Capacity>::new();
assert_eq!(scratch.capacity(), 4);
```

Les plans généraux en octets restent validables indépendamment, mais sont refusés
par ce backend homogène, même s'ils pourraient fortuitement tenir dans le Vec.
Un alignement renforcé demandé par un plan ne devient jamais une garantie du Vec.
Pour un type Rust lui-même suraligné, le Vec garantit son alignement naturel.

`capacity()` est la limite logique. `allocated_capacity()` est la capacité Vec,
qui peut être supérieure ; pour les ZST elle vaut `usize::MAX`, indépendamment
de la limite logique. `capacity_bytes()` est l'empreinte logique CPU,
`allocated_bytes()` celle de la réserve physique (zéro pour les ZST).
`element_size()` et `guaranteed_alignment()` décrivent T, pas une adresse observée.
À la construction, `len()` vaut zéro et `is_empty()` vaut true ; leur valeur
évolue ensuite avec les sessions et les éventuels préfixes conservés après oubli.

## Garanties, limites et périmètre

CTFE vérifie l'arithmétique, les dimensions, les préconditions des conversions,
les layouts, les limites d'allocation, le budget et la compatibilité des plans.
Sur Rust stable, un type associé ou une fonction générique non instanciée ne
force pas ces vérifications. Les constructeurs utilisent des constantes inline
ou `Proof::verify` ; les erreurs peuvent apparaître à la monomorphisation/génération
de code, après un `cargo check` réussi. Les méthodes de traits ne sont pas const ;
l'évaluation d'une magnitude se fait via ses constantes associées. Aucune
arithmétique de conversion statique ne passe à l'exécution.

La réussite d'une allocation reste une condition runtime et est retournée par
`try_new`. Les tests distinguent l'erreur de réserve de l'invalidité statique.
Les preuves ne garantissent pas la mémoire disponible, les durées de vie,
l'initialisation, la possibilité de partager un résultat vivant, ou des droits
d'écriture. Les futures sessions devront imposer la sémantique de réutilisation.
Les implémentations de Nat restent responsables de leurs propres magnitudes.

Le backend reste un Vec sûr, sans MaybeUninit, allocateur personnalisé ou
dépendance supplémentaire. Les sessions, écritures et slices sont désormais
décrites dans [scratch_runtime.md](scratch_runtime.md). Les alignements renforcés
du stockage, initialisations discontinues et autres conteneurs restent des étapes
distinctes. VecStorage demeure privé.

## Fichiers et vérifications

Sources créées :
- `memory/ops.rs`, `alignment.rs`, `layout.rs`, `region.rs`, `plan.rs`.
- `memory/infrastructure_tests.rs`.
- `scratch/mod.rs`, `scratch/storage.rs`.

Sources complétées :
- `memory/unit.rs` (GAT existant conservé), `memory/budget.rs`, `memory/mod.rs`.
- Imports des autres fichiers mémoire : `crate::validation`, indépendamment des collections.
- `collections/mod.rs` et `lib.rs` : exports publics.

Tests : `tests/scratch.rs`, `tests/infrastructure/pass/*.rs`,
`tests/infrastructure/fail/*.{rs,stderr}`. Les fixtures mémoire antérieures
reçoivent l'alias racine validation et leurs diagnostics sont actualisés.
La dépendance trybuild et les changements validation déjà présents sont conservés.

```sh
cargo test -p velum --lib --test scratch --locked --offline
```

Les cas trybuild valides sont présents dans chaque suite pour forcer une vraie
génération de code, y compris les fonctions génériques et les résultats ignorés.
Les snapshots négatifs doivent être relus après une mise à jour du compilateur.
Ils couvrent dimensions, budgets, débordements, layouts, alignements, régions,
preuves privées, preuves d'un autre plan/budget et limites du backend.

Résultat vérifié : **175 tests de bibliothèque réussis, 3 ignorés ; 7 tests
d'intégration réussis**, aucun échec. La suite nouvelle infrastructure contient
1 cas de compilation valide et 22 cas invalides, tous vérifiés avec leurs
diagnostics attendus. Les suites memory et validation antérieures passent aussi.
Le formatage des nouveaux modules et `git diff --check` passent.
