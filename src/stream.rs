use crate::error::{KunQuantError, Result};
use crate::executor::Executor;
use crate::ffi;
use crate::library::Module;
use std::collections::HashMap;
use std::ffi::CString;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::raw::c_char;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static STATE_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn path_to_cstring(path: &Path) -> Result<CString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(CString::new(path.as_os_str().as_bytes())?)
    }
    #[cfg(not(unix))]
    {
        let path_str = path
            .to_str()
            .ok_or_else(|| KunQuantError::InvalidArgument {
                message: "State file path is not valid UTF-8".to_string(),
            })?;
        Ok(CString::new(path_str)?)
    }
}

/// A streaming computation context for real-time factor calculation.
///
/// `StreamContext` provides an interface for real-time factor computation using KunQuant's
/// streaming engine. It maintains internal state for efficient buffer management and supports
/// low-latency processing of market data streams.
///
/// # Lifetime Parameters
///
/// * `'a` - The lifetime of the executor and module references
///
/// # Thread Safety
///
/// This struct is not thread-safe. Each thread should create its own `StreamContext` instance.
///
/// # Memory Management
///
/// The streaming context automatically manages its resources using RAII. The underlying
/// C handle is properly cleaned up when the context is dropped.
pub struct StreamContext<'a> {
    handle: ffi::KunStreamContextHandle,
    num_stocks: usize,
    _executor: &'a Executor,
    _module: &'a Module<'a>,
    // Cache buffer handles to avoid repeated lookups
    buffer_handles: HashMap<String, usize>,
}

impl<'a> StreamContext<'a> {
    /// Creates a new streaming context for real-time factor calculation.
    ///
    /// This function initializes a streaming context that can process market data
    /// in real-time using the specified executor and factor module.
    ///
    /// # Arguments
    ///
    /// * `executor` - Reference to the KunQuant executor that will run the computations
    /// * `module` - Reference to the compiled factor module containing the computation graph
    /// * `num_stocks` - Number of stocks to process
    ///
    /// # Returns
    ///
    /// Returns `Ok(StreamContext)` on success, or an error if:
    /// - The executor handle is invalid
    /// - The module handle is invalid
    /// - The streaming context creation fails in the C library
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use kunquant_rs::{Executor, Library, StreamContext};
    ///
    /// # fn main() -> kunquant_rs::Result<()> {
    /// let executor = Executor::single_thread()?;
    /// let library = Library::load("factor_lib.so")?;
    /// let module = library.get_module("my_factor")?;
    ///
    /// // Create streaming context for 16 stocks
    /// let stream = StreamContext::new(&executor, &module, 16)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(executor: &'a Executor, module: &'a Module<'a>, num_stocks: usize) -> Result<Self> {
        let handle =
            unsafe { ffi::kunCreateStream(executor.handle(), module.handle(), num_stocks) };

        if handle.is_null() {
            return Err(KunQuantError::StreamCreationFailed);
        }

        Ok(StreamContext {
            handle,
            num_stocks,
            _executor: executor,
            _module: module,
            buffer_handles: HashMap::new(),
        })
    }

    /// Creates a streaming context restored from a serialized state file.
    ///
    /// Uses `kunCreateStreamEx` with `KUN_INIT_FILE` to restore internal buffers
    /// and operator states previously saved by [`StreamContext::serialize_states_to_file`].
    /// Restore with the same factor module and `num_stocks` used to save the state.
    ///
    /// # Arguments
    ///
    /// * `executor` - Reference to the KunQuant executor
    /// * `module` - Reference to the compiled streaming factor module
    /// * `num_stocks` - Number of stocks (must match the serialized state)
    /// * `path` - Path to the serialized stream state file
    pub fn from_state_file<P: AsRef<Path>>(
        executor: &'a Executor,
        module: &'a Module<'a>,
        num_stocks: usize,
        path: P,
    ) -> Result<Self> {
        let path_ref = path.as_ref();
        let c_path = path_to_cstring(path_ref)?;
        if !path_ref.exists() {
            return Err(KunQuantError::StreamInitError);
        }

        let extra_args = ffi::KunStreamExtraArgs {
            version: ffi::KUN_API_VERSION,
            init_kind: ffi::KunStateBufferKind::KUN_INIT_FILE,
            init: ffi::KunStreamInit {
                path: c_path.as_ptr(),
            },
        };

        Self::create_ex(executor, module, num_stocks, &extra_args)
    }

    /// Creates a streaming context restored from an in-memory serialized state buffer.
    ///
    /// Uses `kunCreateStreamEx` with `KUN_INIT_MEMORY` to restore internal buffers
    /// and operator states previously saved by [`StreamContext::serialize_states`].
    /// Restore with the same factor module and `num_stocks` used to save the state.
    ///
    /// # Arguments
    ///
    /// * `executor` - Reference to the KunQuant executor
    /// * `module` - Reference to the compiled streaming factor module
    /// * `num_stocks` - Number of stocks (must match the serialized state)
    /// * `state` - Byte slice containing the serialized stream state
    pub fn from_state_bytes(
        executor: &'a Executor,
        module: &'a Module<'a>,
        num_stocks: usize,
        state: &[u8],
    ) -> Result<Self> {
        let extra_args = ffi::KunStreamExtraArgs {
            version: ffi::KUN_API_VERSION,
            init_kind: ffi::KunStateBufferKind::KUN_INIT_MEMORY,
            init: ffi::KunStreamInit {
                memory: ffi::KunStreamMemoryInit {
                    buffer: state.as_ptr() as *const c_char,
                    size: state.len(),
                },
            },
        };

        Self::create_ex(executor, module, num_stocks, &extra_args)
    }

    fn create_ex(
        executor: &'a Executor,
        module: &'a Module<'a>,
        num_stocks: usize,
        extra_args: &ffi::KunStreamExtraArgs,
    ) -> Result<Self> {
        let mut handle: ffi::KunStreamContextHandle = std::ptr::null_mut();
        let status = unsafe {
            ffi::kunCreateStreamEx(
                executor.handle(),
                module.handle(),
                num_stocks,
                extra_args,
                &mut handle,
            )
        };

        match status {
            ffi::KunStatus::KUN_SUCCESS => {
                if handle.is_null() {
                    return Err(KunQuantError::StreamCreationFailed);
                }
                Ok(StreamContext {
                    handle,
                    num_stocks,
                    _executor: executor,
                    _module: module,
                    buffer_handles: HashMap::new(),
                })
            }
            ffi::KunStatus::KUN_INIT_ERROR => Err(KunQuantError::StreamInitError),
            ffi::KunStatus::KUN_INVALID_ARGUMENT => Err(KunQuantError::InvalidArgument {
                message: "Invalid arguments for kunCreateStreamEx".to_string(),
            }),
        }
    }

    /// Serializes the current stream states into an in-memory byte vector.
    ///
    /// The returned bytes can later be passed to [`StreamContext::from_state_bytes`]
    /// to restore the streaming context to this exact point in time.
    pub fn serialize_states(&self) -> Result<Vec<u8>> {
        if self.handle.is_null() {
            return Err(KunQuantError::NullPointer);
        }

        let mut size: usize = 0;
        let status = unsafe {
            ffi::kunStreamSerializeStates(
                self.handle,
                ffi::KunStateBufferKind::KUN_INIT_MEMORY,
                std::ptr::null_mut(),
                &mut size,
            )
        };

        match status {
            ffi::KunStatus::KUN_SUCCESS => return Ok(Vec::new()),
            ffi::KunStatus::KUN_INIT_ERROR => {}
            ffi::KunStatus::KUN_INVALID_ARGUMENT => {
                return Err(KunQuantError::InvalidArgument {
                    message: "Invalid arguments for kunStreamSerializeStates".to_string(),
                });
            }
        }

        let mut buffer = vec![0u8; size];
        let mut written_size = size;
        let status = unsafe {
            ffi::kunStreamSerializeStates(
                self.handle,
                ffi::KunStateBufferKind::KUN_INIT_MEMORY,
                buffer.as_mut_ptr() as *mut c_char,
                &mut written_size,
            )
        };

        match status {
            ffi::KunStatus::KUN_SUCCESS => {
                buffer.truncate(written_size);
                Ok(buffer)
            }
            ffi::KunStatus::KUN_INIT_ERROR => Err(KunQuantError::StreamSerializeError),
            ffi::KunStatus::KUN_INVALID_ARGUMENT => Err(KunQuantError::InvalidArgument {
                message: "Invalid arguments for kunStreamSerializeStates".to_string(),
            }),
        }
    }

    /// Serializes the current stream states to a file on disk.
    ///
    /// The file is written atomically using a temporary file and rename, so an existing
    /// checkpoint is not lost if writing the new state fails.
    ///
    /// The written file can later be passed to [`StreamContext::from_state_file`]
    /// to restore the streaming context to this exact point in time.
    ///
    /// # Errors
    ///
    /// Returns `StreamSerializeError` if KunQuant serialization fails, `Io` for file errors,
    /// or `InvalidArgument` if the path has no file name. Errors from state serialization are
    /// propagated.
    pub fn serialize_states_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let bytes = self.serialize_states()?;
        let path = path.as_ref();
        let file_name = path
            .file_name()
            .ok_or_else(|| KunQuantError::InvalidArgument {
                message: "State file path must have a file name".to_string(),
            })?;
        let mut temp_file_name = file_name.to_os_string();
        temp_file_name.push(format!(
            ".tmp.{}.{}",
            std::process::id(),
            STATE_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let temp_path = path.with_file_name(temp_file_name);

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;

        let result = (|| -> std::io::Result<()> {
            file.write_all(&bytes)?;
            file.sync_all()?;
            if let Ok(metadata) = std::fs::metadata(path) {
                file.set_permissions(metadata.permissions())?;
                file.sync_all()?;
            }
            drop(file);
            std::fs::rename(&temp_path, path)?;
            Ok(())
        })();

        if let Err(error) = result {
            let _ = std::fs::remove_file(temp_path);
            return Err(KunQuantError::Io(error));
        };

        Ok(())
    }

    /// Retrieves the buffer handle for a named input or output buffer.
    ///
    /// Buffer handles are used internally by KunQuant to efficiently identify and access
    /// data buffers. This method caches handles to avoid repeated lookups, improving
    /// performance in streaming scenarios.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the buffer as defined in the factor module. Can be any type
    ///   that implements `AsRef<str>` (e.g., `&str`, `String`, etc.)
    ///
    /// # Returns
    ///
    /// Returns `Ok(handle)` where `handle` is a numeric identifier for the buffer,
    /// or an error if:
    /// - The buffer name is not found in the module
    /// - The streaming context handle is invalid
    /// - The C library call fails
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use kunquant_rs::{Executor, Library, StreamContext, Result};
    /// # fn example(mut stream: StreamContext) -> Result<()> {
    /// // Get handle for input buffer
    /// let input_handle = stream.get_buffer_handle("close")?;
    ///
    /// // Get handle for output buffer
    /// let output_handle = stream.get_buffer_handle("factor_output")?;
    ///
    /// // Works with String as well
    /// let buffer_name = String::from("volume");
    /// let volume_handle = stream.get_buffer_handle(buffer_name)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Performance Notes
    ///
    /// - Handles are cached internally after first lookup
    /// - Subsequent calls for the same buffer name return cached values
    /// - This optimization is crucial for high-frequency streaming applications
    /// - The cache persists for the lifetime of the `StreamContext`
    pub fn get_buffer_handle<N: AsRef<str>>(&mut self, name: N) -> Result<usize> {
        let name_str = name.as_ref();

        if let Some(&handle) = self.buffer_handles.get(name_str) {
            return Ok(handle);
        }

        let c_name = CString::new(name_str)?;
        let handle = unsafe { ffi::kunQueryBufferHandle(self.handle, c_name.as_ptr()) };

        // Note: KunQuant returns SIZE_MAX for invalid buffer names
        if handle == usize::MAX {
            return Err(KunQuantError::BufferHandleNotFound {
                name: name_str.to_string(),
            });
        }

        self.buffer_handles.insert(name_str.to_string(), handle);
        Ok(handle)
    }

    /// Retrieves the current computed data from a named output buffer.
    ///
    /// After calling `run()`, this method provides access to the computed factor values
    /// for the current time step. The returned slice contains values for all stocks.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the output buffer as defined in the factor module
    ///
    /// # Returns
    ///
    /// Returns `Ok(&[f32])` containing the computed values for all stocks, or an error if:
    /// - The buffer name is not found
    /// - The computation hasn't been run yet (call `run()` first)
    /// - The streaming context handle is invalid
    /// - The C library returns a null pointer
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use kunquant_rs::{Executor, Library, StreamContext, Result};
    /// # fn example(mut stream: StreamContext) -> Result<()> {
    /// // Push input data
    /// let prices = vec![100.0, 200.0, 150.0, 75.0, 300.0, 125.0, 90.0, 180.0];
    /// stream.push_data("close", &prices)?;
    ///
    /// // Run computation
    /// stream.run()?;
    ///
    /// // Get computed factor values
    /// let factor_values = stream.get_current_buffer("my_factor")?;
    /// println!("Factor values: {:?}", factor_values);
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Data Validity
    ///
    /// - The returned slice is valid until the next call to `push_data()` or `run()`
    /// - Values may include NaN for stocks where computation is undefined
    /// - The slice length always equals `num_stocks`
    ///
    /// # Safety Notes
    ///
    /// - The returned slice borrows from internal C buffers
    /// - The lifetime is tied to the `StreamContext` instance
    /// - Do not store references beyond the next streaming operation
    pub fn get_current_buffer<N: AsRef<str>>(&mut self, name: N) -> Result<&[f32]> {
        let handle = self.get_buffer_handle(name)?;
        let ptr = unsafe { ffi::kunStreamGetCurrentBuffer(self.handle, handle) };

        if ptr.is_null() {
            return Err(KunQuantError::NullPointer);
        }

        Ok(unsafe { std::slice::from_raw_parts(ptr, self.num_stocks) })
    }

    /// Pushes new market data to a named input buffer for the current time step.
    ///
    /// This method feeds new data into the streaming computation pipeline. The data
    /// represents values for all stocks at a single point in time (e.g., current prices,
    /// volumes, etc.).
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the input buffer as defined in the factor module
    /// * `data` - Slice containing data for all stocks. Length must equal `num_stocks`
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` on success, or an error if:
    /// - The data length doesn't match the number of stocks
    /// - The buffer name is not found
    /// - The streaming context handle is invalid
    /// - The C library call fails
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use kunquant_rs::{Executor, Library, StreamContext, Result};
    /// # fn example(mut stream: StreamContext) -> Result<()> {
    /// // Push closing prices for 8 stocks
    /// let close_prices = vec![100.5, 200.3, 150.7, 75.2, 300.1, 125.8, 90.4, 180.6];
    /// stream.push_data("close", &close_prices)?;
    ///
    /// // Push volume data
    /// let volumes = vec![1000.0, 2000.0, 1500.0, 800.0, 3000.0, 1200.0, 900.0, 1800.0];
    /// stream.push_data("volume", &volumes)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Data Requirements
    ///
    /// - Data must be provided for exactly `num_stocks` securities
    /// - Values should be finite floating-point numbers
    /// - NaN and infinite values may cause computation errors
    /// - Data represents a single time point across all stocks
    ///
    /// # Performance Notes
    ///
    /// - Data is copied into internal buffers managed by KunQuant
    /// - Buffer handles are cached for optimal performance
    /// - This method is designed for high-frequency updates
    pub fn push_data<N: AsRef<str>>(&mut self, name: N, data: &[f32]) -> Result<()> {
        if data.len() != self.num_stocks {
            return Err(KunQuantError::BufferSizeMismatch {
                name: name.as_ref().to_string(),
                expected: self.num_stocks,
                actual: data.len(),
            });
        }

        let handle = self.get_buffer_handle(name)?;
        unsafe {
            ffi::kunStreamPushData(self.handle, handle, data.as_ptr());
        }
        Ok(())
    }

    /// Executes the factor computation on the currently pushed data.
    ///
    /// This method triggers the execution of the factor computation graph using all
    /// input data that has been pushed since the last `run()` call. After successful
    /// execution, computed results can be retrieved using `get_current_buffer()`.
    ///
    /// # Returns
    ///
    /// Returns `Ok(())` on successful computation, or an error if:
    /// - The streaming context handle is invalid
    /// - Required input data hasn't been pushed
    /// - The computation encounters runtime errors
    /// - The C library execution fails
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use kunquant_rs::{Executor, Library, StreamContext, Result};
    /// # fn example(mut stream: StreamContext) -> Result<()> {
    /// // Push all required input data
    /// let close = vec![100.0, 200.0, 150.0, 75.0, 300.0, 125.0, 90.0, 180.0];
    /// let open = vec![99.0, 199.0, 149.0, 74.0, 299.0, 124.0, 89.0, 179.0];
    ///
    /// stream.push_data("close", &close)?;
    /// stream.push_data("open", &open)?;
    ///
    /// // Execute computation
    /// stream.run()?;
    ///
    /// // Now results are available
    /// let results = stream.get_current_buffer("output")?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Execution Model
    ///
    /// - Computation is performed synchronously
    /// - All required inputs must be pushed before calling `run()`
    /// - Results are immediately available after successful execution
    /// - The method can be called repeatedly for streaming scenarios
    ///
    /// # Performance Notes
    ///
    /// - Optimized for low-latency execution
    /// - Uses SIMD instructions when possible
    /// - Memory buffers are reused between calls
    /// - Execution time depends on factor complexity and number of stocks
    pub fn run(&self) -> Result<()> {
        if self.handle.is_null() {
            return Err(KunQuantError::NullPointer);
        }

        unsafe {
            ffi::kunStreamRun(self.handle);
        }
        Ok(())
    }

    /// Returns the number of stocks this streaming context is configured to process.
    ///
    /// This value is set during context creation and determines the expected length
    /// of all input and output data arrays. It cannot be changed after creation.
    ///
    /// # Returns
    ///
    /// The number of stocks as specified when creating the streaming context.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// # use kunquant_rs::{Executor, Library, StreamContext, Result};
    /// # fn example(stream: StreamContext) -> Result<()> {
    /// let num_stocks = stream.num_stocks();
    /// println!("Processing {} stocks", num_stocks);
    ///
    /// // Ensure input data has correct length
    /// let prices = vec![100.0; num_stocks];
    /// // stream.push_data("close", &prices)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Usage Notes
    ///
    /// - All input data arrays must have exactly this length
    /// - All output data arrays will have exactly this length
    /// - The value is immutable for the lifetime of the context
    pub fn num_stocks(&self) -> usize {
        self.num_stocks
    }
}

impl<'a> Drop for StreamContext<'a> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                ffi::kunDestoryStream(self.handle);
            }
        }
    }
}
