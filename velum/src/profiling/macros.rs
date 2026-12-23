#[macro_export]
macro_rules! scope_definition {
    ($name:expr, $category:expr) => {{
        static DEFINITION:
            $crate::profiling::registry::ScopeDefinition =
            $crate::profiling::registry::ScopeDefinition::new(
                $crate::profiling::registry::ScopeDescriptor {
                    name: $name,
                    category: $category,
                    module: module_path!(),
                    file: file!(),
                    line: line!(),
                    column: column!(),
                }
            );

        &DEFINITION
    }};

    ($name:expr) => {
        $crate::scope_definition!($name, module_path!())
    };
}
#[cfg(feature = "profiling-cpu")]
#[macro_export]
macro_rules! profile_scope {
    ($($args:tt)*) => {{
        $crate::profiling::cpu::scope(
            $crate::scope_definition!($($args)*)
        )
    }};
}
#[cfg(not(feature = "profiling-cpu"))]
#[macro_export]
macro_rules! profile_scope {
    ($($args:tt)*) => {
        ()
    };
}