//! Module boundaries: domain modules return data, and ctl-core owns
//! presentation.

use std::{
    fs,
    path::{Path, PathBuf},
};

use rstest::rstest;

use crate::common;

#[rstest]
#[case::println("println!(")]
#[case::eprintln("eprintln!(")]
#[case::print("print!(")]
#[case::eprint("eprint!(")]
fn domain_sources_never_use_stdio_macros(#[case] macro_call: &str) {
    let files = rust_files(&common::crate_root().join("src"));
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        assert!(
            !source.contains(macro_call),
            "{} prints through {macro_call}",
            path.display()
        );
    }
}

#[test]
fn domain_modules_return_data_and_ctl_core_owns_presentation() {
    let src_dir = common::crate_root().join("src");
    for path in rust_files(&src_dir) {
        let source = fs::read_to_string(&path).unwrap();
        let relative = path.strip_prefix(&src_dir).unwrap();
        let name = path.file_name().unwrap().to_string_lossy();
        if matches!(
            name.as_ref(),
            "main.rs" | "cli.rs" | "skill.rs" | "presentation.rs" | "report.rs"
        ) || relative.starts_with("cli")
        {
            continue;
        }
        assert!(
            !source.replace("ctl_core::input", "").contains("ctl_core::"),
            "{} crosses the presentation boundary",
            path.display()
        );
    }
}

#[rstest]
#[case::anstream("anstream =")]
#[case::anstyle("anstyle =")]
#[case::comfy_table("comfy-table =")]
#[case::unicode_width("unicode-width =")]
fn cargo_toml_does_not_depend_on_presentation_crates(#[case] dependency: &str) {
    let cargo = common::crate_file("Cargo.toml");
    assert!(
        !cargo.contains(dependency),
        "qctl directly depends on {dependency}"
    );
}

fn rust_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}
