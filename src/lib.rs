//! # KunQuant-rs
//!
//! [![Crates.io](https://img.shields.io/crates/v/kunquant_rs)](https://crates.io/crates/kunquant_rs)
//! [![Documentation](https://docs.rs/kunquant_rs/badge.svg)](https://docs.rs/kunquant_rs/)
//!
//! Rust bindings for the KunQuant financial factor computation library.
//!
//! KunQuant is an optimizer, code generator and executor for financial expressions
//! and factors. This crate provides safe Rust bindings to the KunQuant C API.
//!
//! ## Features
//!
//! - Batch mode computation for historical data analysis
//! - Stream mode computation for real-time factor calculation
//! - Stream state serialization and restoration (checkpoint/resume) via `StreamContext`
//! - Thread-safe executors with single-thread and multi-thread support
//! - Memory-safe buffer management
//! - Support for both single and double precision floating point data
//!
//! ## Setup
//!
//! Install KunQuant with pip into an active virtual environment (venv or conda), or use the
//! repository's `./kunquant-env`, then build and test with Cargo:
//!
//! ```text
//! pip install KunQuant
//! cargo build
//! cargo test
//! ```
//!
//! The build script detects KunRuntime from the active Python environment and embeds its
//! runtime path. Override discovery with `KUNQUANT_LIB_DIR` or `KUNQUANT_PYTHON`. Downstream
//! binaries can use `DEP_KUNRUNTIME_LIB_DIR` to embed their own runtime path; see the README's
//! "Using kunquant_rs from your own binary" section for an example.
//!
//! ## Example
//!
//! ```rust,no_run
//! use kunquant_rs::{Executor, Library, BufferNameMap, BatchParams, run_graph, Result};
//!
//! fn main() -> Result<()> {
//!     // Create executor and load library
//!     let executor = Executor::single_thread()?;
//!     let library = Library::load("path/to/factor_library.so")?;
//!     let module = library.get_module("my_module")?;
//!
//!     // Set up input/output buffers
//!     let mut buffers = BufferNameMap::new()?;
//!     let mut input_data = vec![1.0f32; 8 * 100]; // 8 stocks, 100 time points
//!     let mut output_data = vec![0.0f32; 8 * 100];
//!
//!     buffers.set_buffer_slice("input", &mut input_data)?;
//!     buffers.set_buffer_slice("output", &mut output_data)?;
//!
//!     // Run computation
//!     let params = BatchParams::full_range(8, 100)?;
//!     run_graph(&executor, &module, &buffers, &params)?;
//!
//!     Ok(())
//! }
//! ```
//!
//! ## Stream state checkpoint
//!
//! State data uses KunQuant's raw format without metadata. Restore it with the same factor module,
//! the same `num_stocks`, and a compatible KunQuant version; mismatches may not be detected.
//!
//! ```rust,no_run
//! use kunquant_rs::{Executor, Library, Result, StreamContext};
//!
//! fn main() -> Result<()> {
//!     let executor = Executor::single_thread()?;
//!     let library = Library::load("path/to/stream_factor.so")?;
//!     let module = library.get_module("stream_factor")?;
//!     let num_stocks = 16;
//!     let stream = StreamContext::new(&executor, &module, num_stocks)?;
//!
//!     stream.serialize_states_to_file("state.bin")?;
//!     let _restored_file =
//!         StreamContext::from_state_file(&executor, &module, num_stocks, "state.bin")?;
//!
//!     let state_bytes = stream.serialize_states()?;
//!     let _restored_memory =
//!         StreamContext::from_state_bytes(&executor, &module, num_stocks, &state_bytes)?;
//!     Ok(())
//! }
//! ```

pub mod batch;
pub mod buffer;
pub mod error;
pub mod executor;
pub mod ffi;
pub mod library;
pub mod stream;

// Re-export main types for convenience
pub use batch::{BatchParams, run_graph};
pub use buffer::BufferNameMap;
pub use error::{KunQuantError, Result};
pub use executor::Executor;
pub use library::{Library, Module};
pub use stream::StreamContext;
