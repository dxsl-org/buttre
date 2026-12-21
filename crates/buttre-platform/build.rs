use std::env;
use std::fs;
use std::path::Path;

fn main() {
    // Detect platform and set cfg
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();

    // Tell cargo to recognize our custom cfg attributes
    println!("cargo:rustc-check-cfg=cfg(platform_windows)");
    println!("cargo:rustc-check-cfg=cfg(platform_macos)");
    println!("cargo:rustc-check-cfg=cfg(platform_linux)");

    match target_os.as_str() {
        "windows" => println!("cargo:rustc-cfg=platform_windows"),
        "macos" => println!("cargo:rustc-cfg=platform_macos"),
        "linux" => println!("cargo:rustc-cfg=platform_linux"),
        _ => println!("cargo:warning=Unknown target OS: {}", target_os),
    }

    // Asset staging: copy keyboards + Nôm DB into target dir.
    // Runs on Windows AND Linux so that cargo-deb/cargo-generate-rpm
    // can pick up `target/release/buttre_nom.db` via the metadata.deb/rpm asset lists.
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    // The workspace root is two levels up from crates/buttre-platform
    let workspace_root = Path::new(&manifest_dir).parent().unwrap().parent().unwrap();
    let src_keyboards = workspace_root.join("keyboards");

    // Honor CARGO_TARGET_DIR instead of assuming `<workspace>/target/<profile>`:
    // derive the profile output dir from OUT_DIR, which cargo always places
    // under `<target>/<profile>/build/` in the REAL target dir. A redirected
    // target (common on a VirtualBox shared folder, where build outputs must
    // live on a real filesystem) would otherwise stage assets where cargo-deb /
    // cargo-generate-rpm never look, and packaging fails on a missing
    // buttre_nom.db. The depth below `build/` is not fixed: cargo ≤1.9x used
    // `build/<pkg>-<hash>/out`, cargo 1.100 uses `build/<pkg>/<hash>/out` — a
    // fixed `nth(3)` staged into `<profile>/build/` and broke the MSI/.deb.
    // The nearest `build` ancestor is the right one: package dirs are never
    // named `build`.
    let out_dir = env::var("OUT_DIR").unwrap();
    let target_dir = Path::new(&out_dir)
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(Path::parent)
        .expect("OUT_DIR is always under <target>/<profile>/build/")
        .to_path_buf();
    let dest_keyboards = target_dir.join("keyboards");

    println!("cargo:rerun-if-changed={}", src_keyboards.display());

    if src_keyboards.exists() {
        if !dest_keyboards.exists() {
            fs::create_dir_all(&dest_keyboards).unwrap();
        }
        for entry in fs::read_dir(src_keyboards).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "toml") {
                let file_name = path.file_name().unwrap();
                let dest_path = dest_keyboards.join(file_name);
                fs::copy(&path, &dest_path).unwrap();
                println!("Copied {} to {}", path.display(), dest_path.display());
            }
        }
    }

    // Copy buttre_nom.db (if available — optional asset; packaging will fail if required and missing)
    let nom_sources = [
        Path::new(&manifest_dir).join("buttre_nom.db"),
        workspace_root
            .join("crates")
            .join("buttre-core")
            .join("resources")
            .join("nom")
            .join("buttre_nom.db"),
        workspace_root.join("buttre_nom.db"),
    ];

    for src in nom_sources.iter() {
        if src.exists() {
            if !target_dir.exists() {
                fs::create_dir_all(&target_dir).unwrap();
            }
            let dest = target_dir.join("buttre_nom.db");
            match fs::copy(src, &dest) {
                Ok(_) => {
                    println!("Copied Nôm DB from {} to {}", src.display(), dest.display());
                    break;
                }
                Err(e) => println!("cargo:warning=Failed to copy Nom DB: {}", e),
            }
        }
    }

    // Windows-only: icon embedding and DLL DEF file
    if target_os == "windows" {
        let icon_path = Path::new(&manifest_dir).join("icons").join("buttre.ico");
        if icon_path.exists() {
            println!("cargo:rerun-if-changed={}", icon_path.display());
            embed_resource::compile("buttre-platform-icon.rc", embed_resource::NONE);
            println!("Embedded icon: {}", icon_path.display());
        } else {
            println!(
                "cargo:warning=Icon file not found at {}",
                icon_path.display()
            );
        }

        embed_version_info(Path::new(&out_dir));

        let def_path = Path::new(&manifest_dir).join("buttre_platform.def");
        if def_path.exists() {
            println!("cargo:rerun-if-changed={}", def_path.display());
            println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def_path.display());
            println!("Using DEF file for DLL exports: {}", def_path.display());
        }
    }
}

/// Embeds a `VERSIONINFO` resource in `buttre.exe` AND `buttre_platform.dll`.
///
/// Code signing (SignPath Foundation) requires every signed binary to carry
/// product name and product version metadata, enforced by the artifact
/// configuration (`.signpath/artifact-configuration.xml`). The resource is
/// generated from the crate version so it can never drift from Cargo.toml.
///
/// `compile_for_everything` links it into the cdylib too — plain `compile`
/// links only into binaries when the crate has one. The icon resource stays
/// bins-only; the two use different resource types, so the exe holds both.
/// One resource serves the exe and the DLL, hence `FILETYPE` VFT_UNKNOWN.
///
/// `PRODUCTVERSION` is the numeric `MAJOR.MINOR.PATCH`, the same value the MSI
/// gets as its ProductVersion (`build_installer.ps1` strips the pre-release
/// suffix), so the signing policy can require one product version per build;
/// the full SemVer (with `-beta`) is kept in the `FileVersion` string.
fn embed_version_info(out_dir: &Path) {
    let major = env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_else(|_| "0".into());
    let minor = env::var("CARGO_PKG_VERSION_MINOR").unwrap_or_else(|_| "0".into());
    let patch = env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "0".into());
    let full = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let numeric = format!("{major}.{minor}.{patch}");

    // ASCII only: rc.exe reads the script in the ANSI code page.
    let rc = format!(
        r#"1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x0L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "DXSL"
            VALUE "FileDescription", "buttre Vietnamese input method"
            VALUE "FileVersion", "{full}"
            VALUE "LegalCopyright", "DXSL Team, GPL-3.0"
            VALUE "ProductName", "buttre"
            VALUE "ProductVersion", "{numeric}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("buttre-version.rc");
    match fs::write(&rc_path, rc) {
        Ok(()) => {
            embed_resource::compile_for_everything(&rc_path, embed_resource::NONE);
            println!("Embedded VERSIONINFO {numeric} ({full})");
        }
        Err(e) => println!("cargo:warning=Failed to write {}: {e}", rc_path.display()),
    }
}
