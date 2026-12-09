// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! These modules must compile against the actual external public API.
//! GPU constructors are deliberately not invoked by ordinary CPU tests.
#![allow(dead_code)]
#[path = "../../doc/examples/effet_custom.rs"]
mod effet_custom;
#[path = "../../doc/examples/pipeline_custom.rs"]
mod pipeline_custom;
#[path = "../../doc/examples/scene_minimale.rs"]
mod scene_minimale;
#[path = "../../doc/examples/particules.rs"]
mod particules;

#[test]
fn custom_effect_satisfies_the_public_trait()
{
    fn accepts_effect<T: velum::effects::RenderEffect>()
    {
    }
    accepts_effect::<effet_custom::OverlayEffect>();
}

#[path = "../../doc/examples/module_particules.rs"]
mod module_particules;

#[test]
fn external_particle_module_satisfies_public_trait()
{
    fn accepts<T: velum::particle::modules::UpdateModule>()
    {
    }
    accepts::<module_particules::Wind>();
}
