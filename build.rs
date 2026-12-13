use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let manifest_path = PathBuf::from(&manifest_dir);
    let kunquant_dir = manifest_path.join("KunQuant");
    let cpp_dir = kunquant_dir.join("cpp");

    println!("cargo:rerun-if-env-changed=KUNQUANT_LIB_DIR");

    let mut possible_lib_paths = Vec::new();
    if let Ok(lib_dir) = env::var("KUNQUANT_LIB_DIR") {
        possible_lib_paths.push(PathBuf::from(lib_dir));
    }
    possible_lib_paths.push(kunquant_dir.join("build"));
    possible_lib_paths.push(kunquant_dir.join("build/lib"));

    // Discover KunQuant/runner inside local kunquant-env across Python versions
    let venv_lib_dir = manifest_path.join("kunquant-env/lib");
    if let Ok(entries) = fs::read_dir(&venv_lib_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("python") {
                possible_lib_paths.push(entry.path().join("site-packages/KunQuant/runner"));
            }
        }
    }

    for lib_path in &possible_lib_paths {
        if lib_path.exists() {
            println!("cargo:rustc-link-search=native={}", lib_path.display());
        }
    }

    // Tell cargo to tell rustc to link the KunRuntime library
    println!("cargo:rustc-link-lib=dylib=KunRuntime");

    // Tell cargo to invalidate the built crate whenever the C++ source changes
    println!("cargo:rerun-if-changed={}", cpp_dir.display());

    // Add include path for the C headers
    println!("cargo:include={}", cpp_dir.display());
}
