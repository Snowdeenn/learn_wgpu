# Proposition uniquement : backend pour régions indépendamment initialisées

**Aucun code unsafe n'est ajouté.** Cette proposition nécessite une validation
explicite avant toute implémentation d'un backend utilisant unsafe.

## Blocages du Vec<T> actuel

Le Vec sûr représente seulement un préfixe entièrement initialisé. Il ne peut pas
initialiser la région B tant que des emplacements précédents de A restent sans T.
Il ne peut donc pas fournir des writers bornés indépendants et parallèles, des
régions avec trous, ou des longueurs indépendantes conservant des offsets fixes.
Son alignement garanti est celui de T. Il ne peut ni promettre un alignement
supérieur, ni exposer un layout hétérogène à partir d'une simple allocation Vec<T>.

Le backend actuel conserve ces fonctionnalités compatibles : initialiser les
régions dans l'ordre, les traiter via slices disjointes, réutiliser un scope après
truncate, filtrer/compacter le préfixe et récupérer le buffer après oubli de droits.

## Alternatives sûres examinées

1. Initialisation complète fournie par le caller, puis découpage : solution actuelle.
   Elle ne nécessite pas T: Default, mais ne permet pas une production dynamique
   indépendante de régions non initialisées.
2. Vec<Option<T>> rempli de None : représentation sûre de trous, sans T artificiel,
   mais layout distinct de T et impossibilité de fournir directement des slices
   contiguës &[T] sans reconstruction/compaction. Ce serait un autre contrat.
3. Un Vec par workspace : rejeté, car multiplie les allocations et ne respecte pas
   le stockage partagé demandé.
4. Bibliothèque d'arène existante : exigerait une étude et une dépendance ; elle ne
   fournit pas automatiquement les garanties de provenance, plans et destruction.

## Backend homogène proposé, à faire approuver

Un stockage `Vec<MaybeUninit<T>>` contiendrait des emplacements valides de
MaybeUninit, initialement sans T. Sa capacité et sa longueur d'emplacements seraient
fixées à la construction, sans mutation de l'allocation pendant les sessions.
Le layout homogène conserve taille et alignement de T. Cela **n'ajoute pas**
d'alignement renforcé ou de support hétérogène ; ces fonctions exigeraient une
proposition d'allocation distincte.

Le backend central posséderait toujours l'allocation et les métadonnées des
emplacements effectivement initialisés. Les workspaces ne seraient jamais leurs
seuls propriétaires : oublier un workspace ne doit pas oublier son état d'initialisation.
Un plan statique peut définir les réservations ; une bitmap ou des intervalles
suivraient les initialisations dynamiques. Leur allocation éventuelle devrait
être réservée et comptabilisée à la construction, avec une limite explicite du
nombre de régions ; aucune croissance cachée pendant l'exécution.

Les droits de chaque région resteraient des emprunts uniques ou des jetons
consommables, indépendamment de la bitmap. Les métadonnées seules ne prouvent pas
l'absence d'alias. Les réutilisations séquentielles nécessiteraient la fin de tous
les emprunts précédents, puis la destruction des éléments enregistrés.

## Invariants et opérations unsafe à isoler

- Provenance : tous les pointeurs dérivent de la même allocation possédée, qui ne
  bouge pas. Aucun pointeur ne provient d'un entier ou d'une allocation distincte.
- Bornes : indices et sommes vérifiés, taille arrondie <= isize::MAX, aucun accès
  hors capacité. Les layouts sont validés avant l'allocation, dont l'échec reste runtime.
- Alignement : garanties effectives de T uniquement ; pas de déduction d'alignement
  renforcé à partir d'un offset symboliquement divisible.
- Initialisation : un emplacement devient initialisé seulement après écriture d'un T
  complet. Les transferts et suppressions mettent à jour l'état central exactement une fois.
- Slices : créer &[T] ou &mut[T] demanderait une opération unsafe uniquement sur un
  intervalle intégralement initialisé, vivant, aligné et couvert par un droit exclusif
  pour le cas mutable. Une longueur/capacité seule ne suffit pas.
- Destruction : `assume_init_drop` demanderait unsafe et ne serait appelé que sur
  les cases enregistrées. Retirer l'état initialisé avant d'appeler Drop évite une
  seconde destruction après une panique. Un garde de nettoyage traiterait les autres
  cases ; une panique double peut toujours abort. Une fuite est préférable à une double destruction.
- Panique pendant une écriture : seuls les T complètement construits sont enregistrés ;
  les ressources de la valeur en cours restent sous la responsabilité normale de Rust.
- ZST : distinguer indices logiques et adresses identiques. Compter les initialisations
  et destructions même sans allocation de données ; respecter l'alignement du pointeur
  utilisé pour les slices vides et non vides de ZST.
- Oubli : le backend conserve propriété et suivi, et peut nettoyer lors d'une nouvelle
  session seulement lorsque les emprunts ne sont plus accessibles.

Les premières opérations unsafe seraient limitées aux conversions MaybeUninit/T,
à la création des slices vérifiées et à la destruction des cases initialisées.
Aucune implémentation manuelle Send/Sync ne doit être ajoutée sans un audit séparé.
Le parallélisme devrait continuer à distribuer des droits disjoints et à centraliser
ou partitionner le suivi sans courses, jamais via plusieurs Vec mutables partagés.

## Tests et critères avant validation

- Miri : provenance, slices, alias, ZST, régions vides, oublis et réutilisations.
- Panic injection après chaque écriture et destruction ; types non Copy avec Drop.
- Aucun double drop, aucune lecture de case non initialisée, nettoyage après oubli.
- Concurrence : régions disjointes, suivi sans courses et refus des droits dupliqués.
- Limites arithmétiques, budgets, alignements naturels/suralignés, échecs d'allocation.
- Propriétés comparées à un modèle sûr Vec<Option<T>>, plus tests négatifs des lifetimes.
- Benchmarks mesurés face au Vec actuel ; unsafe ne sera pas justifié par une hypothèse
  de suppression de bounds checks.

Les alignements renforcés, layouts hétérogènes, padding physique et politiques
anti-false-sharing exigent en outre une allocation réellement conforme au Layout,
une stratégie de destruction par type et un audit propre. Ils ne sont pas inclus
silencieusement dans ce backend homogène proposé.
