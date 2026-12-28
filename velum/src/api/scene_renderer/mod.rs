// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Planning explicite de passes locales et d’effets.
//!
//! Ajouter une passe locale l’insère dans le planning. Ajouter un effet le stocke ;
//! il faut ensuite le planifier avec `append_effect`, `insert_before` ou
//! `insert_after`, et connecter ses entrées. L’exécution prépare les effets puis
//! encode les passes dans l’ordre du planning, sans soumettre les commandes.

mod connections;
mod schedule;
#[cfg(test)]
mod tests;
mod validation;

use super::scene::RenderData;
use crate::{backend::{
    encoder::CommandEncoder, pass::{self, PassContext, PassError}, renderer::Frame,
}, profile_scope};
use crate::effects::RenderEffect;
pub use connections::EffectSource;
use new_collection::{Arena, Id};
pub use schedule::{PassId, ScheduleAnchor, ScheduleError, ScheduledPass};
use std::collections::HashMap;

pub struct EffectEntry
{
    effect: Box<dyn RenderEffect>,
    active: bool,
    inputs: HashMap<String, EffectSource>,
}
pub type EffectId = Id<EffectEntry>;

/// Planning de passes et stockage des effets d’une scène.
///
/// Ne possède pas le cycle de soumission de la frame.
pub struct SceneRenderer
{
    graph:           Option<crate::backend::graph::CompiledGraph>,
    passes:          Arena<PassContext>,
    disabled_passes: Vec<PassId>,
    effects:         Arena<EffectEntry>,
    schedule:        Vec<ScheduledPass>,
}
impl Default for SceneRenderer
{
    fn default() -> Self
    {
        Self::new()
    }
}
impl SceneRenderer
{
    /// Crée un planning vide.

    pub fn new() -> Self
    {
        Self
        {
            graph:           None,
            passes:          Arena::new(),
            disabled_passes: Vec::new(),
            effects:         Arena::new(),
            schedule:        Vec::new(),
        }
    }

    /// Start the scene with a compiled graph. Any subsequently scheduled passes run after it.

    pub fn from_graph(graph: crate::backend::graph::CompiledGraph) -> Self
    {
        Self
        {
            graph: Some(graph),
            ..Self::new()
        }
    }
    pub fn graph(&self) -> Option<&crate::backend::graph::CompiledGraph>
    {
        self.graph.as_ref()
    }

    pub fn replace_graph(&mut self, graph: crate::backend::graph::CompiledGraph)
    {
        self.graph = Some(graph);
    }

    /// Build fresh factories only when the nonzero surface changes.

    pub fn resize_graph(
        &mut self,
        size: [u32;2],
        build: impl FnOnce() -> Result<crate::backend::graph::RenderGraph, crate::backend::graph::GraphError>
    )
        -> Result<bool, crate::backend::graph::GraphError>
    {
        if size.contains(&0)
            || self.graph.as_ref().is_some_and(|g| g.surface == Some(size))
        {
            return Ok(false);
        }
        self.replace_graph(build()?.compile_for(size)?);
        Ok(true)
    }

    /// Consulte l’ordre effectif des passes locales et des passes d’effets.

    pub fn schedule(&self) -> &[ScheduledPass]
    {
        &self.schedule
    }
    /// Stocke une passe locale et l’ajoute à la fin du planning.

    pub fn add_pass(&mut self, pass: PassContext) -> PassId
    {
        let id = self.passes.insert(pass);
        self.schedule.push(ScheduledPass::Local(id));
        id
    }
    /// Stocke un effet sans ajouter ses passes au planning.

    ///

    /// Appeler ensuite `append_effect`, `insert_before` ou `insert_after`.

    pub fn add_effect<E: RenderEffect + 'static>(&mut self, effect: E) -> EffectId
    {
        self
            .effects
            .insert(EffectEntry
            {
                effect: Box::new(effect),
                active: true,
                inputs: HashMap::new(),
            })
    }
    /// Consulte un effet par ID et type concret.

    ///

    /// # Errors

    /// Échoue pour un ID absent ou un type différent du type stocké.

    pub fn effect<E: RenderEffect + 'static>(&self, id: EffectId) -> Result<&E, ScheduleError>
    {
        self.entry(id)?
            .effect
            .as_ref()
            .as_any()
            .downcast_ref()
            .ok_or_else(||
            {
                ScheduleError(format!(
                    "Wrong effect type: expected {}",
                    std::any::type_name::<E>()
                ))
            })
    }
    /// Modifie un effet par ID et type concret.

    ///

    /// # Errors

    /// Échoue pour un ID absent ou un type différent du type stocké.

    pub fn effect_mut<E: RenderEffect + 'static>(&mut self, id: EffectId,) -> Result<&mut E, ScheduleError>
    {
        self
            .effects
            .get_mut(id)
            .ok_or_else(|| ScheduleError("Missing effect".into()))?
            .effect
            .as_mut()
            .as_any_mut()
            .downcast_mut()
            .ok_or_else(||
            {
                ScheduleError(format!(
                    "Wrong effect type: expected {}",
                    std::any::type_name::<E>()
                ))
            })
    }
    fn entry(&self, id: EffectId) -> Result<&EffectEntry, ScheduleError>
    {
        self
            .effects
            .get(id)
            .ok_or_else(|| ScheduleError("Missing effect".into()))
    }
    /// Active ou contourne un effet en validant les connexions résultantes.

    ///

    /// # Errors

    /// En cas de connexion invalide, restaure l’état d’activation précédent.

    pub fn set_effect_active(&mut self, id: EffectId, active: bool) -> Result<(), ScheduleError>
    {
        let old = self.entry(id)?.active;
        self.effects.get_mut(id).unwrap().active = active;
        let check = self
            .validate_dependencies()
            .and_then(|_|
            {
                for effect in self.effects.iter()
                {
                    for source in effect.inputs.values()
                    {
                        self.resolve_source(source.clone())?;
                    }
                }
                Ok(())
            });
        if let Err(e) = check
        {
            self.effects.get_mut(id).unwrap().active = old;
            return Err(e);
        }
        Ok(())
    }
    /// Retire un effet et ses entrées du planning ; retourne sa valeur possédée.

    ///

    /// # Errors

    /// Échoue si l’effet est absent. Les consommateurs de sa sortie doivent être

    /// raccordés à une source valide avant la prochaine exécution.

    pub fn remove_effect(&mut self, id: EffectId) -> Result<Box<dyn RenderEffect>, ScheduleError>
    {
        self.entry(id)?;
        self
            .schedule
            .retain(|p| !matches!(p,ScheduledPass::Effect{effect,..} if *effect==id));
        Ok(self.effects.remove(id).unwrap().effect)
    }
    /// Prépare les effets puis encode les passes actives dans l’ordre du planning.

    ///

    /// # Errors

    /// Propage les erreurs de préparation ou de passe. Abandonner la frame après

    /// un échec ; aucune soumission n’est effectuée ici.

    pub fn execute(&mut self, frame: &mut Frame, data: &mut RenderData) -> Result<(), PassError>
    {
        self.execute_into(&mut frame.encoder, &frame.view, data)
    }

    /// Encode dans un encodeur et une vue fournis par l’hôte.

    ///

    /// L’hôte gère la soumission et le protocole de clôture des ressources préparées

    /// (`backend::submitted` ou `backend::discard`, texte et rapports compris).

    ///

    /// # Errors

    /// Propage les erreurs de préparation et d’encodage. Ne pas soumettre les

    /// commandes partielles après une erreur.

    pub fn execute_into(
        &mut self,
        encoder: &mut CommandEncoder,
        view: &wgpu::TextureView,
        data: &mut RenderData,
    ) -> Result<(), PassError>
    {
        #[cfg(feature = "profiling")]
        let _profiling = crate::profiling::enter_encoder_context(encoder);
        let _scope     = profile_scope!("renderer.execute");

        self
            .prepare_effects()
            .map_err(|error|
            {
                crate::backend::report::diagnostic("effect preparation", error.to_string());
                PassError::Schedule(error)
            })?;
        if let Some(graph) = &mut self.graph
        {
            graph.execute(encoder, view, data)?;
        }
        for scheduled in &self.schedule
        {
            let pass = match *scheduled
            {
                ScheduledPass::Local(id) =>
                {
                    if self.disabled_passes.contains(&id)
                    {
                        continue;
                    }
                    self.passes.get_mut(id).unwrap()
                },
                ScheduledPass::Effect { effect, pass } =>
                {
                    let entry = self.effects.get_mut(effect).unwrap();
                    if !entry.active
                    {
                        continue;
                    }
                    entry.effect.passes_mut().get_mut(pass).unwrap()
                }
            };
            pass::execute_one(pass, encoder, view, data)?;
        }
        Ok(())
    }
    /// Active une passe locale ; un identifiant absent est ignoré.

    pub fn activate_pass(&mut self, id: PassId)
    {
        self.set_pass_active(id, true);
    }
    /// Désactive une passe locale sans la retirer ; un ID absent est ignoré.

    pub fn deactivate_pass(&mut self, id: PassId)
    {
        self.set_pass_active(id, false);
    }
    fn set_pass_active(&mut self, id: PassId, value: bool)
    {
        if value
        {
            self.disabled_passes.retain(|disabled| *disabled != id);
        }
        else if self.passes.get(id).is_some()
            && !self.disabled_passes.contains(&id)
        {
            self.disabled_passes.push(id);
        }
    }
}
/// Point d’entrée du builder de planning.
pub fn renderer() -> SceneRendererBuilder
{
    SceneRendererBuilder::new()
}
#[must_use]
/// Construction progressive d’un planning de scène.
pub struct SceneRendererBuilder
{
    renderer: SceneRenderer,
}
impl Default for SceneRendererBuilder
{
    fn default() -> Self
    {
        Self::new()
    }
}
impl SceneRendererBuilder
{
    pub fn new() -> Self
    {
        Self
        {
            renderer: SceneRenderer::new(),
        }
    }
    pub fn add_pass(&mut self, pass: PassContext) -> PassId
    {
        self.renderer.add_pass(pass)
    }
    pub fn build(self) -> SceneRenderer
    {
        self.renderer
    }
}
