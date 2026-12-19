use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_windows_rc() -> Option<PathBuf> {
    if let Ok(path_var) = env::var("PATH") {
        for dir in env::split_paths(&path_var) {
            let cand = dir.join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    for env_key in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Ok(base) = env::var(env_key) else {
            continue;
        };
        let kits_bin = Path::new(&base).join("Windows Kits").join("10").join("bin");
        let Ok(entries) = fs::read_dir(&kits_bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    None
}

fn main() {
    let icon_rel = Path::new("assets/branding/aimrituals.ico");
    println!("cargo:rerun-if-changed={}", icon_rel.display());

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" || !icon_rel.is_file() {
        return;
    }

    let Some(rc_exe) = find_windows_rc() else {
        println!(
            "cargo:warning=Windows SDK rc.exe not found; aimrituals.exe built without embedded icon."
        );
        return;
    };
    let Ok(out_dir) = env::var("OUT_DIR") else {
        return;
    };
    let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") else {
        return;
    };

    let icon_abs = Path::new(&manifest_dir).join(icon_rel);
    let icon_rc_str = icon_abs.to_string_lossy().replace('\\', "/");
    let rc_path = Path::new(&out_dir).join("aimrituals_icon.rc");
    let res_path = Path::new(&out_dir).join("aimrituals_icon.res");

    if fs::write(&rc_path, format!("1 ICON \"{icon_rc_str}\"\r\n")).is_err() {
        return;
    }

    let status = Command::new(rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    if status.is_ok_and(|s| s.success()) && res_path.is_file() {
        println!("cargo:rustc-link-arg-bin=aimrituals={}", res_path.display());
    }
}
