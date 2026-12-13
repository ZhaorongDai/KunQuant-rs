use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

const TEST_LIBRARIES: &[&str] = &[
    "simple_test_lib.so",
    "alpha001_lib.so",
    "simple_stream_lib.so",
    "stateful_stream_lib.so",
];
const PYTHON_DISCOVERY: &str = "import importlib.util,os;s=importlib.util.find_spec('KunQuant');print(os.path.join(list(s.submodule_search_locations)[0],'runner'))";

static TEST_LIBS_READY: OnceLock<Result<(), String>> = OnceLock::new();
static TEST_LIBS_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub fn test_lib(file_name: &str) -> String {
    let result = {
        let _guard = TEST_LIBS_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        TEST_LIBS_READY.get_or_init(generate_test_libraries).clone()
    };

    if let Err(error) = result {
        panic!("{error}\nHint: install KunQuant with `pip install KunQuant`.");
    }

    format!("test_libs/{file_name}")
}

fn missing_test_libraries(manifest_dir: &Path) -> Vec<&'static str> {
    TEST_LIBRARIES
        .iter()
        .copied()
        .filter(|file_name| !manifest_dir.join("test_libs").join(file_name).is_file())
        .collect()
}

fn runtime_library() -> &'static str {
    match env::consts::OS {
        "windows" => "KunRuntime.lib",
        "macos" => "libKunRuntime.dylib",
        _ => "libKunRuntime.so",
    }
}

fn python_candidates(manifest_dir: &Path) -> Vec<OsString> {
    let mut candidates = Vec::new();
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
            .join(venv_python)
            .into_os_string(),
    );
    candidates.push(OsString::from("python3"));
    candidates.push(OsString::from("python"));
    candidates
}

fn discover_python(manifest_dir: &Path) -> Result<OsString, String> {
    if let Some(python) = option_env!("KUNQUANT_PYTHON") {
        return Ok(OsString::from(python));
    }

    let library = runtime_library();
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
        let runner = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        if runner.join(library).is_file() {
            return Ok(python);
        }
    }

    Err("Could not find a Python environment with KunQuant installed.".to_string())
}

fn generate_test_libraries() -> Result<(), String> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if missing_test_libraries(manifest_dir).is_empty() {
        return Ok(());
    }

    let python = discover_python(manifest_dir)?;
    let output = Command::new(&python)
        .arg("generate_test_factor.py")
        .current_dir(manifest_dir)
        .output()
        .map_err(|error| format!("Could not run Python interpreter {python:?}: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "Test factor generation failed with {}:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let missing = missing_test_libraries(manifest_dir);
    if !missing.is_empty() {
        return Err(format!(
            "Test factor generation did not create: {}\n{}",
            missing.join(", "),
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}
