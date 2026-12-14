pub struct ShaderSource
{
   pub label: Option<String>,
   pub code: String,
   pub origin: ShaderOrigin
}

pub enum ShaderOrigin {
    Inline,
    File(std::path::PathBuf)
}


