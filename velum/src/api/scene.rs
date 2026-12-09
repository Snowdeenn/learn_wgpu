// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Données persistantes de scène et identifiants typés.
//!
//! [`RenderData`] stocke des valeurs possédées, accessibles depuis les opérations
//! de rendu. Un identifiant ne garde pas sa valeur vivante : conserver le conteneur
//! et les propriétaires de ressources aussi longtemps que le dessin en dépend.

use std::any::Any;

use new_collection::{Arena, Id};

use super::scene_renderer::SceneRenderer;
/// Identifiant typé copiable ; ne possède pas la valeur et ne prolonge pas sa vie.
pub struct RenderDataId<T>
{
    raw:     Id<Box<dyn Any>>,
    _marker: std::marker::PhantomData<T>,
}

#[derive(Debug)]
/// Échec d’un accès obligatoire : valeur retirée, identifiant absent ou type invalide.
pub struct RenderDataError
{
    pub handle:        String,
    pub expected_type: &'static str,
}

impl std::fmt::Display for RenderDataError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        write!(
            f,
            "Missing or invalid render data {} (expected {})",
            self.handle, self.expected_type
        )
    }
}

impl std::error::Error for RenderDataError
{
}

impl<T> Copy for RenderDataId<T>
{
}

impl<T> Clone for RenderDataId<T>
{
    fn clone(&self) -> Self
    {
        *self
    }
}

#[derive(Default)]
/// Stockage hétérogène possédant les données persistantes d’une scène.
///
/// La suppression d’une valeur détruit ses propriétaires de ressources. Les IDs
/// ne doivent pas être échangés entre conteneurs distincts.
pub struct RenderData
{
    data: Arena<Box<dyn Any>>,
}

impl RenderData
{
    /// Crée un stockage vide.

    pub fn new() -> Self
    {
        RenderData
        {
            data: Arena::new()
        }
    }

    /// Prend possession de la valeur et retourne son identifiant typé.

    pub fn insert<T: 'static>(&mut self, data: T) -> RenderDataId<T>
    {
        let raw = self.data.insert(Box::new(data));
        RenderDataId
        {
            raw,
            _marker: std::marker::PhantomData,
        }
    }

    /// Emprunte la valeur, ou retourne `None` si l’identifiant est invalide.

    pub fn get<T: 'static>(&self, id: RenderDataId<T>) -> Option<&T>
    {
        self.data.get(id.raw)?.downcast_ref()
    }

    /// Emprunte la valeur en écriture, ou retourne `None` si elle est absente.

    pub fn get_mut<T: 'static>(&mut self, id: RenderDataId<T>) -> Option<&mut T>
    {
        self.data.get_mut(id.raw)?.downcast_mut()
    }

    /// Retire la valeur et transfère sa propriété à l’appelant ; invalide son ID.

    pub fn remove<T: 'static>(&mut self, id: RenderDataId<T>) -> Option<T>
    {
        self.get(id)?;
        self.data.remove(id.raw)?
            .downcast()
            .ok()
            .map(|b| *b)
    }

    /// Emprunte une valeur obligatoire.

    ///

    /// # Errors

    /// Retourne `RenderDataError` si la valeur ne peut pas être retrouvée.

    pub fn require<T: 'static>(&self, id: RenderDataId<T>) -> Result<&T, RenderDataError>
    {
        self
            .get(id)
            .ok_or_else(|| RenderDataError
            {
                handle:        id.raw.to_string(),
                expected_type: std::any::type_name::<T>(),
            })
    }

    /// Emprunte une valeur obligatoire en écriture.

    ///

    /// # Errors

    /// Retourne `RenderDataError` si la valeur ne peut pas être retrouvée.

    pub fn require_mut<T: 'static>(&mut self, id: RenderDataId<T>,) -> Result<&mut T, RenderDataError>
    {
        self
            .get_mut(id)
            .ok_or_else(|| RenderDataError
            {
                handle:        id.raw.to_string(),
                expected_type: std::any::type_name::<T>(),
            })
    }
}

/// Planning de rendu et données possédées associées.
///
/// Le retrait de la scène ne détruit ses ressources qu’à la destruction de cette valeur.
pub struct Scene
{
    pub renderer: SceneRenderer,
    pub data:     RenderData,
}

/// Identifiant d’une scène stockée dans un gestionnaire `Velum`.
pub type SceneId = Id<Scene>;
