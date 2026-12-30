// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

//! Instances CPU, streams GPU et préparation.
//!
//! Les traits décrivent les données applicatives à convertir pour le GPU. Les
//! streams utilisés par les objets de rendu conservent leurs allocations jusqu’à
//! la soumission des commandes qui les référencent.

mod gpu;
mod uploader;
mod source;
mod resolved;

pub use source::ResolvedInstanceSource;
pub use gpu::{
    GpuInstance, InstanceBinding, InstanceSource, InstanceStream, ObjectInstance, submit,
    prepare_batch, submit_batch, submit_with, prepare_with, submit_prepared, PreparedInstances, upload,
    try_prepare_batch_iter, try_prepare_with_iter, prepare_batch_iter, prepare_with_iter,
};
pub use uploader::{InstanceUploader, upload_from};
pub use resolved::{resolve, Resolved};
