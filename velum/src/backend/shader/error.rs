// Copyright (c) 2026 Le Goff Elouan (alias Snowdeen)
// Licensed under LILRR v1.0
// SPDX-License-Identifier: LicenseRef-LILRR-1.0
// See the LICENSE file for details.

use super::naga;

#[derive(Debug)]
pub enum ShaderError
{
    Io(std::io::Error),
    Parse(naga::front::wgsl::ParseError),
    Validation(Box<naga::WithSpan<naga::valid::ValidationError>>),
    Layout(naga::proc::LayoutError),
}

impl std::fmt::Display for ShaderError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            Self::Io(error)         => write!(f, "Failed to read shader source: {error}"),
            Self::Parse(error)      => write!(f, "Failed to parse WGSL shader: {error}"),
            Self::Validation(error) => write!(f, "Shader validation failed: {error}"),
            Self::Layout(error)     => write!(f, "Shader type layout failed: {error}"),
        }
    }
}

impl std::error::Error for ShaderError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        match self
        {
            Self::Io(error)         => Some(error),
            Self::Parse(error)      => Some(error),
            Self::Validation(error) => Some(error.as_ref()),
            Self::Layout(error)     => Some(error),
        }
    }
}

impl From<std::io::Error> for ShaderError
{
    fn from(error: std::io::Error) -> Self
    {
        Self::Io(error)
    }
}

impl From<naga::front::wgsl::ParseError> for ShaderError
{
    fn from(error: naga::front::wgsl::ParseError) -> Self
    {
        Self::Parse(error)
    }
}

impl From<Box<naga::WithSpan<naga::valid::ValidationError>>> for ShaderError
{
    fn from(error: Box<naga::WithSpan<naga::valid::ValidationError>>) -> Self
    {
        Self::Validation(error)
    }
}

impl From<naga::WithSpan<naga::valid::ValidationError>> for ShaderError
{
    fn from(error: naga::WithSpan<naga::valid::ValidationError>) -> Self
    {
        Self::Validation(Box::new(error))
    }
}

impl From<naga::proc::LayoutError> for ShaderError
{
    fn from(error: naga::proc::LayoutError) -> Self
    {
        Self::Layout(error)
    }
}
