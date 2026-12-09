// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Erreurs de préparation et de raccordement des effets.

use std::fmt;

use crate::backend::target::RenderTargetId;

#[derive(Debug)]
pub enum EffectError
{
    UnknownInput(String),
    MissingInput(String),
    MissingTarget(RenderTargetId),
    IncompatibleInput
    {
        name:   String,
        reason: String
    },
}

impl fmt::Display for EffectError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        match self
        {
            Self::UnknownInput(name) => write!(f, "Unknown effect input: {name}"),
            Self::MissingInput(name) => write!(f, "Missing required effect input: {name}"),
            Self::MissingTarget(id)  => write!(f, "Missing effect target: {id}"),
            Self::IncompatibleInput { name, reason } =>
            {
                write!(f, "Incompatible effect input {name}: {reason}")
            }
        }
    }
}

impl std::error::Error for EffectError
{
}
