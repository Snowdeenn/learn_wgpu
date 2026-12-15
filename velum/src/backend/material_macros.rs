// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

/// Schema with explicitly numbered groups. Entries are the same values as the builder.
#[macro_export]
macro_rules! binding_schema {
    ($($group:expr => [$($entry:expr),* $(,)?]),* $(,)?) => {
        $crate::backend::BindingSchema { groups: vec![$($crate::backend::GroupSchema { index: $group, entries: vec![$($entry),*] }),*] }
    };
}
#[macro_export]
macro_rules! try_binding_set {
    ($(context_id: $context_id:expr,)? group: $group:expr, entries: [$($binding:expr => $resource:expr),* $(,)?] $(,)?) => {{
        let context = None$(.or($context_id))?;
        match $crate::backend::context::try_context(context) {
            Some(context) => $crate::backend::bindings::create(&context, $group, vec![$(($binding, $resource)),*]),
            None => Err($crate::backend::RenderError::new("binding set", "GPU context is missing")),
        }
    }};

    (context: $context:expr, group: $group:expr, entries: [$($binding:expr => $resource:expr),* $(,)?] $(,)?) => {
        $crate::backend::bindings::create($context, $group, vec![$(($binding, $resource)),*])
    };
}
#[macro_export]
macro_rules! binding_set { ($($tokens:tt)*) => { $crate::try_binding_set!($($tokens)*).expect("Invalid binding set") }; }
/// An optional leading `context_id` checks that the pipeline belongs to that GPU context.
#[macro_export]
macro_rules! try_material {
    (context_id: $context_id:expr, context: $context:expr, bindings: [$($binding:expr),* $(,)?] $(,)?) => {
        (|| {
            let pipeline = $context;
            let gpu = $crate::backend::context::try_context($context_id)
                .ok_or_else(|| $crate::backend::RenderError::new("material", "GPU context is missing"))?;
            if !pipeline.context().same_device(&gpu) {
                return Err($crate::backend::RenderError::new("material", "GPU context mismatch"));
            }
            $crate::backend::material::create(pipeline, vec![$($binding),*])
        })()
    };
    (context: $context:expr, bindings: [$($binding:expr),* $(,)?] $(,)?) => {
        $crate::backend::material::create($context, vec![$($binding),*])
    };
}
#[macro_export]
macro_rules! material { ($($tokens:tt)*) => { $crate::try_material!($($tokens)*).expect("Invalid material") }; }
#[macro_export]
macro_rules! try_compute_context {
    ($(context_id: $context_id:expr,)? shader: $shader:expr, schema: $schema:expr $(,)?) => {{
        let context = None$(.or($context_id))?;
        $crate::try_compute_context!(context: context, shader: $shader, schema: $schema)
    }};
    (context: $context:expr, shader: $shader:expr, schema: $schema:expr $(,)?) => {
        $crate::backend::context::try_context($context)
            .ok_or_else(|| $crate::backend::RenderError::new("compute pipeline", "GPU context is missing"))
            .and_then(|context| {
            $crate::backend::pipeline::create_compute(&context, $crate::backend::pipeline::ComputePipelineDescriptor {
                schema: ($schema).into(),
                ..$crate::backend::pipeline::ComputePipelineDescriptor::new($shader)
            })
        })
    };
}
#[macro_export]
macro_rules! compute_context { ($($tokens:tt)*) => { $crate::try_compute_context!($($tokens)*).expect("Invalid compute context") }; }
