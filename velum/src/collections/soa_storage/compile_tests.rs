//! Compile checks for aliasing and lifetime guarantees of the safe query API.
//! The module is currently private, so a small standalone crate loads a copy of
//! its actual sources. No GPU dependencies or extra test framework are needed.

use std::{fs, path::PathBuf, process::Command, time::{SystemTime, UNIX_EPOCH}};

struct CompileFixture(PathBuf);

impl CompileFixture
{
    fn new() -> Self
    {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir()
            .join(format!("velum-soa-{}-{nonce}", std::process::id()));
        let fixture     = Self(directory);
        let collections = fixture.0.join("collections");
        fs::create_dir_all(collections.join("soa_storage")).unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/collections");
        fs::copy(source.join("soa_storage.rs"), collections.join("soa_storage.rs")).unwrap();
        for entry in fs::read_dir(source.join("soa_storage")).unwrap()
        {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|extension| extension == "rs")
            {
                fs::copy(entry.path(), collections.join("soa_storage").join(entry.file_name()))
                    .unwrap();
            }
        }
        fs::write(collections.join("mod.rs"), "pub mod soa_storage;\n").unwrap();
        fixture
    }

    fn check(&self, name: &str, body: &str, errors: &[&str])
    {
        let source = format!(
            "#![allow(dead_code, unused_imports)]\n\
             mod collections;\n\
             use collections::soa_storage::{{Index, Query, SoaStorage}};\n\
             fn main() {{\n{body}\n}}\n"
        );
        let input = self.0.join("main.rs");
        fs::write(&input, source).unwrap();
        let output = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .arg("--edition=2024")
            .arg("--emit=metadata")
            .arg(&input)
            .arg("-o")
            .arg(self.0.join("main.rmeta"))
            .output()
            .expect("rustc must be available to check query compilation");
        let diagnostics = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.success(), errors.is_empty(), "{name}:\n{diagnostics}");
        for error in errors
        {
            assert!(diagnostics.contains(error), "{name}: missing {error}:\n{diagnostics}");
        }
    }
}

impl Drop for CompileFixture
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn query_compilation_enforces_access_and_lifetime_rules()
{
    let fixture = CompileFixture::new();
    fixture.check("valid_shared_and_mutable_queries", r#"
        let mut storage = SoaStorage::new();
        storage.push((1_u32, String::from("one")));
        let first = Query::<&u32>::new().fetch(&storage);
        let (second, names) = Query::<(&u32, &String)>::new().fetch(&storage);
        assert_eq!(first, second);
        assert_eq!(names[0], "one");
        let (ids, names) = Query::<(&u32, &mut String)>::new().fetch(&mut storage);
        names[0] = ids[0].to_string();
    "#, &[]);

    let cases: &[(&str, &str, &[&str])] = &[
        ("mutable_query_on_shared_storage", r#"
            let storage = SoaStorage::<(u32,)>::new();
            let _ = Query::<&mut u32>::new().fetch(&storage);
        "#, &["E0308", "mutability"]),
        ("mixed_tuple_on_shared_storage", r#"
            let storage = SoaStorage::<(u32, String)>::new();
            let _ = Query::<(&u32, &mut String)>::new().fetch(&storage);
        "#, &["E0308", "mutability"]),
        ("two_writes_to_same_column", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let _ = Query::<(&mut u32, &mut u32)>::new().fetch(&mut storage);
        "#, &["E0277", "Distinct"]),
        ("read_then_write_to_same_column", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let _ = Query::<(&u32, &mut u32)>::new().fetch(&mut storage);
        "#, &["E0277", "Distinct"]),
        ("write_then_read_to_same_column", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let _ = Query::<(&mut u32, &u32)>::new().fetch(&mut storage);
        "#, &["E0277", "Distinct"]),
        ("conflict_in_tuple_tail", r#"
            let mut storage = SoaStorage::<(bool, u32)>::new();
            let _ = Query::<(&bool, &mut u32, &u32)>::new().fetch(&mut storage);
        "#, &["E0277", "Distinct"]),
        ("missing_column", r#"
            let storage = SoaStorage::<(u32,)>::new();
            let _ = Query::<&String>::new().fetch(&storage);
        "#, &["E0277"]),
        ("wrong_explicit_index", r#"
            let storage = SoaStorage::<(u32, bool)>::new();
            let _ = Query::<&u32>::new().fetch::<_, Index<1>>(&storage);
        "#, &["E0277"]),
        ("ambiguous_column_type", r#"
            let storage = SoaStorage::<(u32, u32)>::new();
            let _ = Query::<&u32>::new().fetch(&storage);
        "#, &["type annotations needed"]),
        ("mutate_storage_during_shared_query", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let ids = Query::<&u32>::new().fetch(&storage);
            storage.push((2,));
            assert_eq!(ids.len(), 0);
        "#, &["E0502"]),
        ("overlapping_mutable_queries", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let first = Query::<&mut u32>::new().fetch(&mut storage);
            let second = Query::<&mut u32>::new().fetch(&mut storage);
            assert_eq!(first.len(), second.len());
        "#, &["E0499"]),
        ("shared_read_during_mutable_query", r#"
            let mut storage = SoaStorage::<(u32,)>::new();
            let first = Query::<&mut u32>::new().fetch(&mut storage);
            let second = Query::<&u32>::new().fetch(&storage);
            assert_eq!(first.len(), second.len());
        "#, &["E0502"]),
        ("result_outlives_storage", r#"
            let ids;
            {
                let storage = SoaStorage::<(u32,)>::new();
                ids = Query::<&u32>::new().fetch(&storage);
            }
            assert_eq!(ids.len(), 0);
        "#, &["E0597"]),
        ("result_cannot_be_promoted_to_static", r#"
            fn escape() -> &'static [u32] {
                let storage = SoaStorage::<(u32,)>::new();
                Query::<&u32>::new().fetch(&storage)
            }
        "#, &["E0515"]),
        ("shared_result_cannot_be_mutated", r#"
            let storage = SoaStorage::<(u32,)>::new();
            let ids = Query::<&u32>::new().fetch(&storage);
            ids[0] = 2;
        "#, &["E0594"]),
    ];
    for (name, body, errors) in cases
    {
        fixture.check(name, body, errors);
    }
}
