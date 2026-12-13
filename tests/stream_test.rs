use kunquant_rs::{Executor, KunQuantError, Library, Result, StreamContext};
use std::path::Path;

const NUM_STOCKS_ALIGNED: usize = 64;
const NUM_STOCKS_UNALIGNED: usize = 63;

#[test]
fn test_stream_creation_only() -> Result<()> {
    // Check if streaming test library exists
    let lib_path = "test_libs/simple_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    // Create executor and load library
    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("simple_stream_test")?;

    // Just try to create stream context
    let _stream = StreamContext::new(&executor, &module, NUM_STOCKS_ALIGNED)?;

    println!("✓ Stream context created successfully!");
    Ok(())
}

#[test]
fn test_stream_buffer_handles() -> Result<()> {
    let lib_path = "test_libs/simple_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("simple_stream_test")?;

    let mut stream = StreamContext::new(&executor, &module, NUM_STOCKS_ALIGNED)?;

    // Try to get buffer handles (only the ones actually used by the factor)
    let input_names = ["close", "open", "high", "low"];
    let output_names = ["simple_stream"];

    println!("Testing input buffer handles:");
    for name in &input_names {
        match stream.get_buffer_handle(name) {
            Ok(handle) => println!("  {} -> handle {}", name, handle),
            Err(e) => println!("  {} -> ERROR: {:?}", name, e),
        }
    }

    println!("Testing output buffer handles:");
    for name in &output_names {
        match stream.get_buffer_handle(name) {
            Ok(handle) => println!("  {} -> handle {}", name, handle),
            Err(e) => println!("  {} -> ERROR: {:?}", name, e),
        }
    }

    println!("✓ Buffer handle test completed!");
    Ok(())
}

#[test]
fn test_stream_single_step() -> Result<()> {
    let lib_path = "test_libs/simple_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("simple_stream_test")?;

    let mut stream = StreamContext::new(&executor, &module, NUM_STOCKS_ALIGNED)?;

    // Create simple test data
    let mut close_data = Vec::new();
    let mut open_data = Vec::new();
    let mut high_data = Vec::new();
    let mut low_data = Vec::new();
    for _ in 0..NUM_STOCKS_ALIGNED {
        let rand_datas = vec![
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
        ];
        close_data.push(100.0 + rand_datas[0] as f32);
        open_data.push(99.0 + rand_datas[1] as f32);
        high_data.push(101.0 + rand_datas[2] as f32);
        low_data.push(98.0 + rand_datas[3] as f32);
    }
    println!("Pushing input data...");

    // Push data step by step with error checking (only the required inputs)
    println!("  Pushing close data...");
    stream.push_data("close", &close_data)?;

    println!("  Pushing open data...");
    stream.push_data("open", &open_data)?;

    println!("  Pushing high data...");
    stream.push_data("high", &high_data)?;

    println!("  Pushing low data...");
    stream.push_data("low", &low_data)?;

    println!("Running computation...");
    stream.run()?;

    println!("Getting output data...");
    let output_data = stream.get_current_buffer("simple_stream")?;

    println!("{}", output_data.len());
    println!("Results:");
    for i in 0..NUM_STOCKS_ALIGNED {
        let expected = (close_data[i] - open_data[i]) / (high_data[i] - low_data[i] + 0.001);
        let actual = output_data[i];
        println!(
            "  Stock {}: expected {:.6}, actual {:.6}",
            i, expected, actual
        );
    }

    println!("✓ Single step stream test completed!");

    Ok(())
}

#[test]
fn test_stream_single_step_unaligned() -> Result<()> {
    let lib_path = "test_libs/simple_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("simple_stream_test")?;

    let mut stream = StreamContext::new(&executor, &module, NUM_STOCKS_UNALIGNED)?;

    // Create simple test data
    let mut close_data = Vec::new();
    let mut open_data = Vec::new();
    let mut high_data = Vec::new();
    let mut low_data = Vec::new();
    for _ in 0..NUM_STOCKS_UNALIGNED {
        let rand_datas = vec![
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
            rand::random::<f32>() * 10.0,
        ];
        close_data.push(100.0 + rand_datas[0] as f32);
        open_data.push(99.0 + rand_datas[1] as f32);
        high_data.push(101.0 + rand_datas[2] as f32);
        low_data.push(98.0 + rand_datas[3] as f32);
    }
    println!("Pushing input data...");

    // Push data step by step with error checking (only the required inputs)
    println!("  Pushing close data...");
    stream.push_data("close", &close_data)?;

    println!("  Pushing open data...");
    stream.push_data("open", &open_data)?;

    println!("  Pushing high data...");
    stream.push_data("high", &high_data)?;

    println!("  Pushing low data...");
    stream.push_data("low", &low_data)?;

    println!("Running computation...");
    stream.run()?;

    println!("Getting output data...");
    let output_data = stream.get_current_buffer("simple_stream")?;

    println!("{}", output_data.len());
    println!("Results:");
    for i in 0..NUM_STOCKS_UNALIGNED {
        let expected = (close_data[i] - open_data[i]) / (high_data[i] - low_data[i] + 0.001);
        let actual = output_data[i];
        println!(
            "  Stock {}: expected {:.6}, actual {:.6}",
            i, expected, actual
        );
    }

    println!("✓ Single step stream test completed!");

    Ok(())
}

fn assert_slices_close(expected: &[f32], actual: &[f32], label: &str) {
    assert_eq!(expected.len(), actual.len(), "{label}: length mismatch");
    for (i, (&e, &a)) in expected.iter().zip(actual.iter()).enumerate() {
        if e.is_nan() && a.is_nan() {
            continue;
        }
        assert!((e - a).abs() < 1e-5, "{label}[{i}]: expected {e}, got {a}");
    }
}

#[test]
fn test_stream_state_serialize_restore_memory() -> Result<()> {
    let lib_path = "test_libs/stateful_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Stateful streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("stateful_stream_test")?;

    for num_stocks in [NUM_STOCKS_ALIGNED, NUM_STOCKS_UNALIGNED] {
        let mut original = StreamContext::new(&executor, &module, num_stocks)?;

        // Warm up the stateful stream for 8 steps (window = 5)
        for step in 0..8 {
            let close: Vec<f32> = (0..num_stocks)
                .map(|s| 100.0 + (step as f32) * 1.5 + (s as f32) * 0.25)
                .collect();
            original.push_data("close", &close)?;
            original.run()?;
        }

        // Serialize states to memory and restore into a new context
        let state_bytes = original.serialize_states()?;
        assert!(
            !state_bytes.is_empty(),
            "Serialized state should not be empty"
        );

        let mut restored =
            StreamContext::from_state_bytes(&executor, &module, num_stocks, &state_bytes)?;

        // Feed identical subsequent steps to both streams and verify exact match
        for step in 8..16 {
            let close: Vec<f32> = (0..num_stocks)
                .map(|s| 100.0 + ((step * 7 + s * 3) % 29) as f32 * 0.7)
                .collect();
            original.push_data("close", &close)?;
            original.run()?;

            restored.push_data("close", &close)?;
            restored.run()?;

            for out_name in ["avg5", "std5", "tsrank5"] {
                let expected = original.get_current_buffer(out_name)?.to_vec();
                let actual = restored.get_current_buffer(out_name)?;
                assert_slices_close(&expected, actual, &format!("{out_name}@step{step}"));
            }
        }
    }

    Ok(())
}

#[test]
fn test_stream_state_serialize_restore_file() -> Result<()> {
    let lib_path = "test_libs/stateful_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Stateful streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("stateful_stream_test")?;

    let num_stocks = NUM_STOCKS_ALIGNED;
    let mut original = StreamContext::new(&executor, &module, num_stocks)?;

    for step in 0..8 {
        let close: Vec<f32> = (0..num_stocks)
            .map(|s| 50.0 + (step as f32) * 2.0 - (s as f32) * 0.1)
            .collect();
        original.push_data("close", &close)?;
        original.run()?;
    }

    let state_file = std::env::temp_dir().join(format!(
        "kunquant_rs_stream_state_{}.bin",
        std::process::id()
    ));
    original.serialize_states_to_file(&state_file)?;
    assert!(state_file.exists());

    let mut restored = StreamContext::from_state_file(&executor, &module, num_stocks, &state_file)?;
    let _ = std::fs::remove_file(&state_file);

    for step in 8..14 {
        let close: Vec<f32> = (0..num_stocks)
            .map(|s| 60.0 + ((step * 11 + s * 5) % 31) as f32 * 0.5)
            .collect();
        original.push_data("close", &close)?;
        original.run()?;

        restored.push_data("close", &close)?;
        restored.run()?;

        for out_name in ["avg5", "std5", "tsrank5"] {
            let expected = original.get_current_buffer(out_name)?.to_vec();
            let actual = restored.get_current_buffer(out_name)?;
            assert_slices_close(&expected, actual, &format!("file:{out_name}@step{step}"));
        }
    }

    Ok(())
}

#[test]
fn test_stream_state_serialize_restore_file_overwrite() -> Result<()> {
    let lib_path = "test_libs/stateful_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Stateful streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("stateful_stream_test")?;

    let num_stocks = NUM_STOCKS_ALIGNED;
    let mut original = StreamContext::new(&executor, &module, num_stocks)?;

    for step in 0..8 {
        let close: Vec<f32> = (0..num_stocks)
            .map(|s| 50.0 + (step as f32) * 2.0 - (s as f32) * 0.1)
            .collect();
        original.push_data("close", &close)?;
        original.run()?;
    }

    let state_file = std::env::temp_dir().join(format!(
        "kunquant_rs_stream_state_atomic_{}.bin",
        std::process::id()
    ));
    original.serialize_states_to_file(&state_file)?;

    for step in 8..14 {
        let close: Vec<f32> = (0..num_stocks)
            .map(|s| 60.0 + ((step * 11 + s * 5) % 31) as f32 * 0.5)
            .collect();
        original.push_data("close", &close)?;
        original.run()?;
    }

    let second_state = original.serialize_states()?;
    original.serialize_states_to_file(&state_file)?;

    let temp_prefix = format!("{}.tmp.", state_file.file_name().unwrap().to_string_lossy());
    assert!(
        !std::fs::read_dir(state_file.parent().unwrap())
            .expect("failed to read checkpoint directory")
            .filter_map(std::result::Result::ok)
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .starts_with(&temp_prefix)),
        "temporary checkpoint file was not removed"
    );

    let restored = StreamContext::from_state_file(&executor, &module, num_stocks, &state_file)?;
    assert_eq!(restored.serialize_states()?, second_state);
    std::fs::remove_file(&state_file).expect("failed to remove checkpoint file");

    Ok(())
}

#[cfg(unix)]
#[test]
fn test_stream_state_serialize_restore_file_non_utf8_path() -> Result<()> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let lib_path = "test_libs/stateful_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Stateful streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("stateful_stream_test")?;

    let num_stocks = NUM_STOCKS_ALIGNED;
    let mut original = StreamContext::new(&executor, &module, num_stocks)?;
    for step in 0..8 {
        let close: Vec<f32> = (0..num_stocks)
            .map(|s| 50.0 + (step as f32) * 2.0 - (s as f32) * 0.1)
            .collect();
        original.push_data("close", &close)?;
        original.run()?;
    }

    let mut file_name = b"kunquant_rs_state_\xff_".to_vec();
    file_name.extend_from_slice(std::process::id().to_string().as_bytes());
    file_name.extend_from_slice(b".bin");
    let state_file = std::env::temp_dir().join(OsStr::from_bytes(&file_name));

    original.serialize_states_to_file(&state_file)?;
    let restored = StreamContext::from_state_file(&executor, &module, num_stocks, &state_file)?;
    assert_eq!(restored.serialize_states()?, original.serialize_states()?);
    std::fs::remove_file(&state_file).expect("failed to remove checkpoint file");

    Ok(())
}

#[test]
fn test_stream_state_restore_errors() -> Result<()> {
    let lib_path = "test_libs/stateful_stream_lib.so";
    if !Path::new(lib_path).exists() {
        panic!(
            "Stateful streaming test library not found. Please run 'python generate_test_factor.py' first"
        );
    }

    let executor = Executor::single_thread()?;
    let library = Library::load(lib_path)?;
    let module = library.get_module("stateful_stream_test")?;

    // Truncated memory state should fail with StreamInitError
    let truncated = vec![0u8; 4];
    let err = StreamContext::from_state_bytes(&executor, &module, NUM_STOCKS_ALIGNED, &truncated)
        .err()
        .expect("expected error for truncated state bytes");
    assert!(matches!(err, KunQuantError::StreamInitError));

    // Nonexistent state file should fail with StreamInitError
    let err = StreamContext::from_state_file(
        &executor,
        &module,
        NUM_STOCKS_ALIGNED,
        "/nonexistent_kunquant_state_dir/state.bin",
    )
    .err()
    .expect("expected error for nonexistent state file");
    assert!(matches!(err, KunQuantError::StreamInitError));

    // Serializing to an unwritable/nonexistent directory should fail with StreamSerializeError
    let stream = StreamContext::new(&executor, &module, NUM_STOCKS_ALIGNED)?;
    let err = stream
        .serialize_states_to_file("/nonexistent_kunquant_state_dir/state.bin")
        .expect_err("expected error for unwritable state file path");
    assert!(matches!(err, KunQuantError::StreamSerializeError));

    Ok(())
}
