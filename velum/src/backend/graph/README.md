# Render Graph de Velum

Un `RenderGraph` décrit une exécution sur une seule queue. Chaque `RenderNode`
déclare ses lectures et écritures, y compris les attachments et les ressources
capturées par ses opérations. Le compilateur ne déduit pas ces accès du WGSL.
Les chemins manuels restent disponibles après le graph dans `SceneRenderer`.

## Exemple complet

Cette passe efface une texture exportée. La séquence vide suffit car le clear
appartient au descripteur de passe. L'hôte fournit une vue de surface valide.

```no_run
use velum::backend::{context::Context, encoder, graph::*, pass::*};

fn clear(ctx: &Context, surface: &wgpu::TextureView, size: [u32; 2])
    -> Result<(), Box<dyn std::error::Error>>
{
    if size.contains(&0) { return Ok(()); }
    let mut g = RenderGraph::new(ctx);
    let color = g.create_surface_texture(wgpu::TextureDescriptor {
        label: Some("color"),
        size: wgpu::Extent3d::default(),
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        mip_level_count: 1,
        sample_count: 1,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }, [1.0, 1.0]);
    g.add(RenderNode {
        label: "clear".into(), read: vec![], write: vec![color], always_execute: false,
        pass: PassContext::Render {
            label: Some("clear"),
            attachement: RenderAttachement {
                colors: vec![Some(ColorAttachement {
                    target: PassTarget::Offscreen(color),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLUE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth: None,
            },
            operation: GraphOperation::Deferred(Box::new(move |resources| {
                let _texture = resources.texture(color)?;
                Ok(Box::new(RenderSequence::default()))
            })),
        },
    });
    g.export(color);
    let mut compiled = g.compile_for(size)?;
    let mut data = velum::RenderData::new();
    let mut commands = encoder::CommandEncoder::new(ctx, None);
    compiled.execute(&mut commands, surface, &mut data)?;
    encoder::submit(commands.finish());
    assert!(compiled.resource(color).is_some());
    Ok(())
}
```

La scène de `src/scene/3d/setup.rs` montre le cas multi-passes avec
`PresentOperation`, une caméra importée et un depth buffer exporté.
Les deux sondes écrivent chacune un pixel dans une région de 16 octets.
Elles sont forcées par `always_execute` pour illustrer le partage temporel.

## Accès et ordre

`create_texture` et `create_buffer` réservent des noms logiques. La version
zéro d'un import (`import_texture`, `import_buffer`) peut être lue directement.
Importer une seule fois chaque texture et chaque plage de buffer. Les plages
qui se chevauchent sont refusées. Utiliser les handles uniquement dans leur graph.

`version(id, n)` identifie un nouveau contenu du même stockage. Les numéros
peuvent être espacés. Une version lue nécessite un producteur unique, sauf
pour l'état initial importé. Une passe qui préserve le contenu lit la version
précédente et écrit la suivante. Cela vaut aussi pour `LoadOp::Load`, sauf
chargement direct de l'import initial. Une version abandonnée avec
`StoreOp::Discard` ne peut être relue ni exportée.

Les racines sont les exports, les écritures sur la surface ou sur les imports
et les effets externes marqués `always_execute`. Seuls leurs producteurs
transitifs sont gardés. Une écriture seule ne maintient pas la version précédente.
Le tri place le producteur avant ses lecteurs (RAW), les lecteurs avant
l'écriture suivante (WAR), et les écritures successives dans l'ordre des
versions (WAW). Les passes prêtes sont départagées par ordre de déclaration.
Un cycle vivant ou une version exportée écrasée est une erreur.
Les factories `FnOnce` des passes conservées construisent les opérations une
fois après allocation. Leur ordre de construction ne définit pas l'ordre GPU.

## Stockage et exécutions successives

Les intervalles inclusifs sont agrégés par ressource. Un export atteint
la position virtuelle après la dernière passe, même sans accès pour un import.
Par défaut une ressource garde son propre stockage. `full_overwrite(id)` est
une promesse explicite pour toute la ressource. À chaque exécution, la première
utilisation de cette version doit initialiser intégralement les octets, couches,
échantillons et niveaux nécessaires avant lecture. Une écriture partielle,
un dessin sans clear ou un upload par queue ne constituent pas cette garantie.
Ne pas marquer les ressources persistantes, externes ou accessibles au CPU.

Le plan choisit le premier objet compatible libre strictement avant la passe.
Les textures exigent les mêmes paramètres hors label et ordre des formats de vue.
Les buffers exigent taille et usages identiques. Le backend aligne les régions
et conserve les leases. Les buffers transitoires mappables sont refusés.
Les offsets dynamiques, bindings et copies doivent rester dans la région et
respecter les alignements du device. Aucun partage de heap explicite.

Les factories peuvent conserver les objets via des bindings pour leurs passes
déclarées uniquement. `CompiledGraph::resource` masque les allocations partagées.
Pour les autres, seule une version exportée garantit le contenu final, jusqu'à
la prochaine écriture. Les versions ne sont pas des instantanés.

Soumettre les exécutions complètes dans l'ordre d'encodage sur la même queue.
Plusieurs frames peuvent rester en vol. La fin de l'encodage ne synchronise
pas le GPU. L'hôte ordonne les écritures CPU et les copies externes sur les
imports et exports, et attend la disponibilité avant mapping. Éviter les
exécutions concurrentes, les soumissions réordonnées et tout accès externe
au stockage partagé. Ces contrats ne sont pas vérifiables dans les closures.

## Dimensions et diagnostics

`compile()` utilise les dimensions absolues. `compile_for([w,h])` résout
également les textures 2D relatives par arrondi supérieur de chaque produit
positif, en conservant les couches. `SceneRenderer::resize_graph(size, build)`
ignore une taille inchangée ou nulle. L'hôte suspend le rendu à taille nulle.
La fonction reconstruit un graph neuf en capturant les pipelines réutilisables.
Une erreur retournée conserve le graph précédent. Pour un changement de format
ou d'import à taille constante, recompiler et appeler `replace_graph`.

`graph().stats` est un instantané de compilation. Les dépendances comptent
les contraintes par ressource avant déduplication des arcs. Le ratio vaut
réutilisations / ressources transitoires conservées. Les pics concernent les
transitoires et incluent les deux bornes. Les octets estiment les données utiles
des textures et régions, hors imports, padding, pages réservées et surcoûts du
pilote. Une taille inconnue ou un dépassement donne `None`. La VRAM réelle
ne se déduit pas de ces compteurs. Le panneau 3D expose aussi les intervalles.
