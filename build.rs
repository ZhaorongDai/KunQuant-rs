use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PYTHON_DISCOVERY: &str = "import importlib.util,os;s=importlib.util.find_spec('KunQuant');print(os.path.join(list(s.submodule_search_locations)[0],'runner'))";

fn runtime_library(target_os: &str) -> &'static str {
    match target_os {
        "windows" => "KunRuntime.lib",
        "macos" => "libKunRuntime.dylib",
        _ => "libKunRuntime.so",
    }
}

fn python_candidates(manifest_dir: &Path) -> Vec<OsString> {
    let mut candidates = Vec::new();
    if let Some(python) = env::var_os("KUNQUANT_PYTHON") {
        candidates.push(python);
    }

    let venv_python = if cfg!(windows) {
        Path::new("Scripts").join("python.exe")
    } else {
        Path::new("bin").join("python")
    };
    if let Some(venv) = env::var_os("VIRTUAL_ENV") {
        candidates.push(PathBuf::from(venv).join(&venv_python).into_os_string());
    }

    let conda_python = if cfg!(windows) {
        PathBuf::from("python.exe")
    } else {
        Path::new("bin").join("python")
    };
    if let Some(conda) = env::var_os("CONDA_PREFIX") {
        candidates.push(PathBuf::from(conda).join(conda_python).into_os_string());
    }

    candidates.push(
        manifest_dir
            .join("kunquant-env")
            .join(&venv_python)
            .into_os_string(),
    );
    candidates.push(OsString::from("python3"));
    candidates.push(OsString::from("python"));
    candidates
}

fn discover_with_python(manifest_dir: &Path, library: &str) -> Option<(PathBuf, OsString)> {
    for python in python_candidates(manifest_dir) {
        let Ok(output) = Command::new(&python)
            .arg("-c")
            .arg(PYTHON_DISCOVERY)
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }

        let lib_dir = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        if lib_dir.join(library).is_file() {
            return Some((lib_dir, python));
        }
    }
    None
}

fn discover_fallback(manifest_dir: &Path, library: &str) -> Option<PathBuf> {
    let kunquant_dir = manifest_dir.join("KunQuant");
    let mut candidates = vec![kunquant_dir.join("build"), kunquant_dir.join("build/lib")];

    let venv_lib_dir = manifest_dir.join("kunquant-env/lib");
    if let Ok(entries) = fs::read_dir(venv_lib_dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("python") {
                candidates.push(entry.path().join("site-packages/KunQuant/runner"));
            }
        }
    }

    candidates
        .into_iter()
        .find(|candidate| candidate.join(library).is_file())
}

fn discover_runtime(manifest_dir: &Path, library: &str) -> Option<(PathBuf, Option<OsString>)> {
    if let Some(explicit_dir) = env::var_os("KUNQUANT_LIB_DIR") {
        let explicit_dir = PathBuf::from(explicit_dir);
        if explicit_dir.join(library).is_file() {
            return Some((explicit_dir, None));
        }
        println!(
            "cargo:warning=KUNQUANT_LIB_DIR={:?} does not contain {}; continuing runtime discovery",
            explicit_dir, library
        );
    }

    if let Some((lib_dir, python)) = discover_with_python(manifest_dir, library) {
        return Some((lib_dir, Some(python)));
    }

    discover_fallback(manifest_dir, library).map(|lib_dir| (lib_dir, None))
}

fn main() {
    for name in [
        "KUNQUANT_LIB_DIR",
        "KUNQUANT_PYTHON",
        "VIRTUAL_ENV",
        "CONDA_PREFIX",
        "PATH",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_else(|_| env::consts::OS.into());
    let library = runtime_library(&target_os);

    let runtime = discover_runtime(&manifest_dir, library).and_then(|(lib_dir, python)| {
        let lib_dir = fs::canonicalize(&lib_dir).unwrap_or(lib_dir);
        let path = lib_dir.to_string_lossy();
        if path.contains('\n') || path.contains('\r') {
            println!("cargo:warning=Ignoring KunRuntime directory with line break: {lib_dir:?}");
            None
        } else {
            Some((lib_dir, python))
        }
    });

    if let Some((lib_dir, python)) = runtime {
        println!("cargo:rustc-link-search=native={}", lib_dir.display());
        if target_os != "windows" {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib_dir.display());
        }
        println!("cargo:rustc-env=KUNQUANT_RUNTIME_DIR={}", lib_dir.display());
        println!("cargo:lib_dir={}", lib_dir.display());
        if let Some(python) = python {
            let python = python.to_string_lossy();
            if python.contains('\n') || python.contains('\r') {
                println!("cargo:warning=Ignoring KUNQUANT_PYTHON with line break: {python:?}");
            } else {
                println!("cargo:rustc-env=KUNQUANT_PYTHON={python}");
            }
        }
    } else {
        println!(
            "cargo:warning=KunRuntime not found; install KunQuant (`pip install KunQuant`) in the active Python environment, or set KUNQUANT_LIB_DIR / KUNQUANT_PYTHON"
        );
        // This missing path makes Cargo retry runtime discovery on later builds.
        let not_found = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("kunruntime-not-found");
        println!("cargo:rerun-if-changed={}", not_found.display());
    }

    println!("cargo:rustc-link-lib=dylib=KunRuntime");
}
