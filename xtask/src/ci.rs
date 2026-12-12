//! Host-only CI gate. No UART, no [`sticky_host::Layout`].
//!
//! One workspace, one lockfile. Never `--workspace` on the host rustc
//! (that pulls Xtensa members). Firmware jobs use `cargo +esp -p` only.

use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

use sticky_host::flash_app_impl::{read_app_image, validate_esp32s3_image};
use sticky_host::partition_layouts::FACTORY_32MB_V1;
use sticky_host::{build_fw, BuildFwArgs, Error, FirmwareImage};

const ESP_TARGET: &str = "xtensa-esp32s3-none-elf";

/// Same hint as `build-fw`: source the script `espup` printed.
const ESP_TOOLCHAIN_HINT: &str = "\
need the esp toolchain (source the script `espup` printed, often \
`$HOME/export-esp.sh`)";

/// Run the repository gate and optionally check release firmware payloads.
pub fn run(repo_root: &Path, release_firmware: bool) -> Result<(), Error> {
    step(repo_root, "cargo", &["fmt", "--check", "--all"])?;

    host_clippy_test(repo_root, &[])?;
    host_clippy_test(repo_root, &["--all-features"])?;
    host_clippy_test(repo_root, &["-p", "ssd1677-gray4", "--no-default-features"])?;

    require_cargo_esp()?;
    fw_clippy(repo_root, "simple-debug-fw", None)?;
    fw_clippy(repo_root, "simple-debug-fw", Some("operator"))?;
    fw_clippy(repo_root, "embassy-debug-fw", None)?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("mic"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("radio"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("pair"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("spi20"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("sd"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("charge"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("remote-debug"))?;
    fw_clippy(repo_root, "embassy-debug-fw", Some("storage-test"))?;

    require_on_path("rumdl", "cargo install rumdl")?;
    step(repo_root, "rumdl", &["check"])?;
    buf_lint(repo_root)?;

    require_on_path("cargo-machete", "cargo install cargo-machete")?;
    // `cargo machete` from inside `cargo xtask` forwards `machete` as a search
    // path (cargo plugin argv). The binary takes no subcommand name.
    step(repo_root, "cargo-machete", &[])?;

    require_on_path("cargo-audit", "cargo install cargo-audit")?;
    step(repo_root, "cargo", &["audit"])?;

    if release_firmware {
        firmware_releases(repo_root)?;
    }
    Ok(())
}

/// Link and measure each image before another Embassy variant replaces it.
fn firmware_releases(repo_root: &Path) -> Result<(), Error> {
    require_on_path("espflash", "cargo install espflash --locked")?;
    let app0 = FACTORY_32MB_V1
        .entries
        .iter()
        .find(|entry| entry.label == "app0")
        .expect("factory layout has app0");
    for (image, feature) in [
        (FirmwareImage::SimpleDebug, None),
        (FirmwareImage::EmbassyDebug, None),
        (FirmwareImage::EmbassyDebug, Some("remote-debug")),
        (FirmwareImage::EmbassyDebug, Some("storage-test")),
    ] {
        let package = image.package();
        let variant = feature.unwrap_or("default");
        eprintln!("==> release firmware: {package} ({variant})");
        let output = build_fw(
            repo_root,
            &BuildFwArgs {
                image,
                features: feature.into_iter().map(str::to_owned).collect(),
                release: true,
            },
        )?;

        let payload = read_app_image(&output.bin, app0.size)?;
        validate_esp32s3_image(&payload)?;
        let used = payload.len();
        let free = app0.size as usize - used;
        println!(
            "{package} ({variant}): {used} app0 bytes used, {free} free of {}",
            app0.size
        );
    }
    Ok(())
}

fn host_clippy_test(repo_root: &Path, extra: &[&str]) -> Result<(), Error> {
    let mut clippy = vec!["clippy", "--locked", "--all-targets"];
    clippy.extend_from_slice(extra);
    clippy.extend_from_slice(&["--", "-D", "warnings"]);
    step(repo_root, "cargo", &clippy)?;

    let mut test = vec!["test", "--locked"];
    test.extend_from_slice(extra);
    step(repo_root, "cargo", &test)
}

fn fw_clippy(repo_root: &Path, package: &str, feature: Option<&str>) -> Result<(), Error> {
    // Bins only. `--all-targets` compiles the implicit test harness, which
    // needs crate `test`; `-Zbuild-std=core,alloc` does not provide it.
    let mut args = vec![
        "+esp",
        "clippy",
        "--locked",
        "--bins",
        "-p",
        package,
        "--target",
        ESP_TARGET,
        "-Zbuild-std=core,alloc",
    ];
    if package == "embassy-debug-fw" {
        if let Some(feature) = feature {
            if sticky_host::embassy_debug_needs_no_default_features(&[feature.to_string()]) {
                args.push("--no-default-features");
            }
        }
    }
    if let Some(feature) = feature {
        args.push("--features");
        args.push(feature);
    }
    args.extend_from_slice(&["--", "-D", "warnings"]);
    let mut command = Command::new("cargo");
    sticky_host::build_fw::configure_firmware_linker(&mut command);
    sticky_host::build_fw::configure_storage_bindgen(&mut command);
    command.current_dir(repo_root).args(&args);
    eprintln!("==> cargo {}", args.join(" "));
    let status = command
        .status()
        .map_err(|error| Error::Device(error.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Device(format!("firmware clippy failed: {package}")))
    }
}

fn require_cargo_esp() -> Result<(), Error> {
    let status = Command::new("cargo")
        .args(["+esp", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Error::Device(ESP_TOOLCHAIN_HINT.into())),
        Err(error) => Err(Error::Device(format!(
            "failed to spawn cargo +esp: {error}; {ESP_TOOLCHAIN_HINT}"
        ))),
    }
}

fn require_on_path(bin: &str, install: &str) -> Result<(), Error> {
    if executable_on_path(bin) {
        return Ok(());
    }
    eprintln!("ci: `{bin}` is not on PATH");
    eprintln!("install: {install}");
    Err(Error::Device(format!(
        "{bin} is not on PATH; install with `{install}`"
    )))
}

fn executable_on_path(name: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

fn buf_lint(repo_root: &Path) -> Result<(), Error> {
    let buf = buf_tools::buf_bin_path();
    eprintln!("==> {} lint", buf.display());
    let status = Command::new(&buf)
        .arg("lint")
        .current_dir(repo_root.join("protos"))
        .status()
        .map_err(|error| Error::Device(format!("failed to spawn buf: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Device("ci failed: buf lint".into()))
    }
}

fn step(repo_root: &Path, program: &str, args: &[&str]) -> Result<(), Error> {
    let shown = std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("==> {shown}");
    let mut command = Command::new(program);
    // Espressif's Clang defaults to Xtensa, including when host bindgen omits
    // a target. Let host steps discover system Clang and keep the espup
    // settings in the parent for the firmware commands.
    for key in ["LIBCLANG_PATH", "CLANG_PATH"] {
        if env::var_os(key).is_some_and(|path| {
            Path::new(&path)
                .components()
                .any(|component| component.as_os_str() == "esp-clang")
        }) {
            command.env_remove(key);
        }
    }
    let status = command
        .args(args)
        .current_dir(repo_root)
        .status()
        .map_err(|error| Error::Device(format!("failed to spawn {program}: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Device(format!("ci failed: {shown}")))
    }
}
