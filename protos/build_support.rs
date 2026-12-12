// Shared REGEN_PROTO=1 helper. Included from crate build.rs files.
// Locates official buf via buf-tools and local protoc plugins
// under target/proto-plugins (installed on first regen).

use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Walk from a crate manifest to the workspace root (`protos/` sibling).
pub fn workspace_root(manifest_dir: &Path) -> PathBuf {
    manifest_dir
        .ancestors()
        .find(|p| p.join("protos").join("buf.yaml").is_file())
        .map(Path::to_path_buf)
        .expect("workspace root with protos/buf.yaml")
}

/// Install missing plugins into `target/proto-plugins/<crate>/<version>/bin`.
fn ensure_plugin_bin_dirs(root: &Path) -> Vec<PathBuf> {
    let cache = root.join("target").join("proto-plugins");
    let plugins: &[(&str, &str, &str)] = &[
        ("protoc-gen-buffa", "protoc-gen-buffa", "0.9.2"),
        (
            "protoc-gen-buffa-packaging",
            "protoc-gen-buffa-packaging",
            "0.9.2",
        ),
        ("protoc-gen-connect-rust", "connectrpc-codegen", "0.10.0"),
    ];
    let mut bins = Vec::with_capacity(plugins.len());
    for &(exe, crate_name, version) in plugins {
        let dest = cache.join(crate_name).join(version);
        let bin = dest.join("bin");
        let path = bin.join(format!("{exe}{}", env::consts::EXE_SUFFIX));
        if !path.is_file() {
            let status = Command::new(env!("CARGO"))
                .args(["install", "--locked", "--root"])
                .arg(&dest)
                .arg("--version")
                .arg(version)
                .arg(crate_name)
                .status()
                .unwrap_or_else(|error| panic!("cargo install {crate_name}: {error}"));
            assert!(
                status.success(),
                "cargo install {crate_name} {version} failed"
            );
        }
        bins.push(bin);
    }
    bins
}

/// Run `buf generate --template protos/buf.gen.<kind>.yaml` from the workspace root.
///
/// Templates live next to [`buf.yaml`] so `paths` stay inside the module.
/// `kind` is `wire` or `broker`.
pub fn buf_generate(root: &Path, kind: &str) {
    let buf = buf_tools::buf_bin_path();
    let plugins = ensure_plugin_bin_dirs(root);
    let path = env::var_os("PATH").unwrap_or_default();
    let path = env::join_paths(plugins.into_iter().chain(env::split_paths(&path)))
        .expect("PATH with versioned protoc plugins");
    let template = root.join("protos").join(format!("buf.gen.{kind}.yaml"));
    let mut cmd = Command::new(&buf);
    cmd.args(["generate", "--template"]);
    cmd.arg(&template);
    cmd.current_dir(root.join("protos"));
    cmd.env("PATH", path);
    let status = cmd
        .status()
        .unwrap_or_else(|error| panic!("buf generate: {error}"));
    assert!(
        status.success(),
        "buf generate failed for {}",
        template.display()
    );
}

/// Rerun when IDL or gen templates change.
pub fn rerun_if_protos(root: &Path, kind: &str) {
    println!("cargo:rerun-if-env-changed=REGEN_PROTO");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("protos").join("buf.yaml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("protos")
            .join(format!("buf.gen.{kind}.yaml"))
            .display()
    );
    let proto_root = root.join("protos").join("sticky");
    if let Ok(walker) = std::fs::read_dir(&proto_root) {
        walk_protos(&proto_root, walker);
    }
}

fn walk_protos(_dir: &Path, entries: std::fs::ReadDir) {
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(inner) = std::fs::read_dir(&path) {
                walk_protos(&path, inner);
            }
        } else if path.extension() == Some(OsStr::new("proto"))
            || path.file_name() == Some(OsStr::new("buf.yaml"))
        {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}
