// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.


crate::create_marker!(
    StorageRead,
    StorageReadWrite,
    StorageVertex,
    Uniform,
    Index,
    Vertex
);

pub trait BufferKind
{
    const USAGE: wgpu::BufferUsages;
}

pub trait BindableBufferKind: BufferKind
{
    const BINDING_TYPE: wgpu::BufferBindingType;
}

impl BindableBufferKind for StorageRead
{
    const BINDING_TYPE: wgpu::BufferBindingType =
        wgpu::BufferBindingType::Storage
    {
        read_only: true
    };
}

impl BindableBufferKind for StorageVertex
{
    const BINDING_TYPE: wgpu::BufferBindingType =
        wgpu::BufferBindingType::Storage
    {
        read_only: true
    };
}

impl BindableBufferKind for StorageReadWrite
{
    const BINDING_TYPE: wgpu::BufferBindingType =
        wgpu::BufferBindingType::Storage
    {
        read_only: false
    };
}

impl BindableBufferKind for Uniform
{
    const BINDING_TYPE: wgpu::BufferBindingType = wgpu::BufferBindingType::Uniform;
}

impl BufferKind for StorageReadWrite
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE;
}

impl BufferKind for StorageRead
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE;
}

impl BufferKind for StorageVertex
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::VERTEX);
}

impl BufferKind for Uniform
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::UNIFORM;
}

impl BufferKind for Index
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::INDEX;
}

impl BufferKind for Vertex
{
    const USAGE: wgpu::BufferUsages = wgpu::BufferUsages::VERTEX;
}
