// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use new_collection::Arena;

use super::SceneError;
use super::scene::{Scene, SceneId};
use crate::backend::renderer::Frame;

#[derive(Default)]
/// Collection de scènes dont une seule peut être active.
///
/// Ne possède ni fenêtre ni boucle de simulation.
pub struct Velum
{
    scenes: Arena<Scene>,
    active: Option<SceneId>,
}

impl Velum
{
    /// Crée un gestionnaire vide, sans scène active.

    pub fn new() -> Self
    {
        Velum
        {
            scenes: Arena::new(),
            active: None,
        }
    }

    #[inline]
    /// Stocke une scène sans l’activer et retourne son identifiant.

    pub fn add_scene(&mut self, scene: Scene) -> SceneId
    {
        self.scenes.insert(scene)
    }

    #[inline]
    /// Sélectionne la scène à rendre.

    ///

    /// # Errors

    /// Retourne `SceneError::MissingScene` si l’identifiant est absent ou retiré.

    /// La sélection précédente est conservée en cas d’erreur.

    pub fn activate(&mut self, scene: SceneId) -> Result<(), SceneError>
    {
        self
            .scenes
            .get(scene)
            .ok_or(SceneError::MissingScene(scene))?;
        self.active = Some(scene);
        Ok(())
    }

    /// Retourne la sélection courante, ou `None` après désactivation.

    pub fn active_scene(&self) -> Option<SceneId>
    {
        self.active
    }

    /// Retire la sélection sans détruire les scènes ni suspendre leur simulation.

    pub fn deactivate(&mut self)
    {
        self.active = None;
    }

    #[inline]
    /// Accède aux données et au planning ; retourne `None` pour un ID absent.

    pub fn scene_mut(&mut self, scene: SceneId) -> Option<&mut Scene>
    {
        self.scenes.get_mut(scene)
    }

    #[inline]
    /// Consulte une scène ; retourne `None` pour un ID absent.

    pub fn scene(&self, scene: SceneId) -> Option<&Scene>
    {
        self.scenes.get(scene)
    }

    #[inline]
    /// Retire et retourne une scène, et la désactive si elle était sélectionnée.

    ///

    /// La valeur retournée possède encore ses ressources jusqu’à sa destruction.

    pub fn remove_scene(&mut self, scene: SceneId) -> Option<Scene>
    {
        self.scenes.get(scene)?;
        if let Some(active) = self.active
        {
            if active == scene
            {
                self.active = None;
            }
        }
        self.scenes.remove(scene)
    }

    /// Encode la scène active dans la frame sans la soumettre.

    ///

    /// # Errors

    /// Échoue sans scène active, pour une scène absente ou si une passe échoue.

    /// Après une erreur, abandonner la frame au lieu d’appeler `finish`.

    pub fn render(&mut self, frame: &mut Frame) -> Result<(), SceneError>
    {
        let Some(scene) = self.active else
        {
            return Err(SceneError::NoActiveScene);
        };

        let Scene { renderer, data } = self
            .scene_mut(scene)
            .ok_or(SceneError::MissingScene(scene))?;

        if let Err(e) = renderer.execute(frame, data)
        {
            return Err(SceneError::Pass(e));
        }
        ;

        Ok(())
    }
}
