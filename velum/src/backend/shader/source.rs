#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ShaderSource
{
    pub label:  Option<String>,
    pub code:   String,
    pub origin: ShaderOrigin
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ShaderOrigin
{
    Inline,
    File(std::path::PathBuf)
}


