# Texte, caméra et particules

## Ressources et instances de texte

`text::register(TextDescription)` crée un texte façonnable possédé. La description
contient contenu, famille, poids, style, taille, hauteur de ligne, largeur maximale,
alignement et wrapping. Les polices sont découvertes via le système avec fallback.

```rust
use velum::backend::text;

let label = text::register(text::TextDescription {
    content: "Bonjour Velum",
    font_size: 20.0,
    line_height: 26.0,
    ..Default::default()
})?;
let mut instance = text::Text::new(label.id(), text::TextSpace::Screen);
instance.position = [20.0, 20.0];
instance.color = [1.0, 1.0, 1.0, 1.0];
```

Conserver `label` tant que l'instance est utilisée. `set_text` et `set_layout`
actualisent la ressource sans changer son ID. Plusieurs instances peuvent utiliser
le même texte à des positions différentes. `TextInstance` permet un type applicatif
personnalisé, avec TextId et TextPlacement.

`TextSpace::Screen` utilise des coordonnées logiques multipliées par le DPI.
`World` utilise la conversion de Camera2D. L'ancre choisit le point d'alignement,
le clip est un rectangle en pixels logiques écran même pour un texte monde.

## Préparer puis dessiner

Avant l'encodage du texte :

```rust
let batch = text::create_batch()?; // Conserver le propriétaire entre les frames.
text::prepare(batch.id(), &texts, &text::TextView {
    resolution,
    scale_factor,
    camera: &camera,
})?;
```

Dans une RenderOperation :

```rust
text::draw(batch.id(), pass)?;
```

Les polices, textes, caches et atlas sont partagés. Chaque lot possède son renderer,
son viewport et son état : plusieurs lots peuvent être préparés avec des vues
différentes, puis dessinés dans leurs passes respectives. Conserver le propriétaire
retourné par `create_batch()` ; son abandon retire le lot du stockage.
Chaque lot accepte une préparation et un dessin par cycle. Un second dessin
produit `AlreadyDrawn`, une seconde préparation du même lot `FramePending`.
La soumission ou l'abandon de la frame réinitialise tous les lots et nettoie l'atlas.
Avec un encodeur externe, appeler `submitted()` après soumission, ou `discard()`
après avoir abandonné tous les encodeurs et buffers de commandes concernés.
Ce chemin est distinct des objets de RenderPhase.

`Frame::finish` remet le cycle à zéro après soumission. Si l'on soumet soi-même,
appeler `text::submitted` après la soumission. Pour un abandon bas niveau, détruire
d'abord les encodeurs/command buffers concernés puis appeler `text::discard`.
Ne jamais soumettre ensuite ces anciennes commandes.

## Caméra 2D

`Camera2D::new`, `set_pos`, `set_zoom`, `get_view_proj` et `world_to_screen`
fournissent les conversions. `get_view_proj` doit recevoir une taille non nulle
adaptée à la cible dessinée, pas systématiquement la taille de la surface.

La matrice doit être écrite dans le buffer utilisé par le shader des objets.
Préparer le texte avec cette caméra n'actualise pas automatiquement ce buffer.

`Camera2DController` est un outil optionnel pour l'hôte : transmettre les touches,
événements souris et positions, appeler update avec dt, puis end_frame. Velum ne
capture pas automatiquement les événements winit pour l'application.

## Particules

Voir le [guide des particules](particules.md) pour construire une description,
choisir les modules intégrés, créer et retirer des instances, préparer leur rendu
et écrire des modules personnalisés.
