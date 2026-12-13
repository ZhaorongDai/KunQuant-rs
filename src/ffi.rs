use libc::size_t;
use std::os::raw::{c_char, c_int, c_void};

// Opaque handle types from KunQuant C API
pub type KunExecutorHandle = *mut c_void;
pub type KunLibraryHandle = *mut c_void;
pub type KunModuleHandle = *mut c_void;
pub type KunBufferNameMapHandle = *mut c_void;
pub type KunStreamContextHandle = *mut c_void;

/// KunQuant C API version for `KunStreamExtraArgs::version`.
pub const KUN_API_VERSION: size_t = 1;

/// State buffer initialization / serialization kind.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum KunStateBufferKind {
    KUN_INIT_NONE = 0,
    KUN_INIT_FILE = 1,
    KUN_INIT_MEMORY = 2,
}

/// Status code returned by extended KunQuant C API functions.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum KunStatus {
    KUN_SUCCESS = 0,
    KUN_INIT_ERROR = 1,
    KUN_INVALID_ARGUMENT = 2,
}

/// Memory buffer descriptor inside `KunStreamInit`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KunStreamMemoryInit {
    pub buffer: *const c_char,
    pub size: size_t,
}

/// Union holding either a file path or a memory buffer for stream state restoration.
#[repr(C)]
#[derive(Clone, Copy)]
pub union KunStreamInit {
    pub path: *const c_char,
    pub memory: KunStreamMemoryInit,
}

/// Extra arguments passed to `kunCreateStreamEx`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KunStreamExtraArgs {
    pub version: size_t,
    pub init_kind: KunStateBufferKind,
    pub init: KunStreamInit,
}

#[link(name = "KunRuntime")]
unsafe extern "C" {
    // Executor management
    pub fn kunCreateSingleThreadExecutor() -> KunExecutorHandle;
    pub fn kunCreateMultiThreadExecutor(numthreads: c_int) -> KunExecutorHandle;
    pub fn kunDestoryExecutor(ptr: KunExecutorHandle);

    // Library management
    pub fn kunLoadLibrary(path_or_name: *const c_char) -> KunLibraryHandle;
    pub fn kunGetModuleFromLibrary(lib: KunLibraryHandle, name: *const c_char) -> KunModuleHandle;
    pub fn kunUnloadLibrary(ptr: KunLibraryHandle);

    // Buffer name map management
    pub fn kunCreateBufferNameMap() -> KunBufferNameMapHandle;
    pub fn kunDestoryBufferNameMap(ptr: KunBufferNameMapHandle);
    pub fn kunSetBufferNameMap(ptr: KunBufferNameMapHandle, name: *const c_char, buffer: *mut f32);
    pub fn kunEraseBufferNameMap(ptr: KunBufferNameMapHandle, name: *const c_char);

    // Batch computation
    pub fn kunRunGraph(
        exec: KunExecutorHandle,
        m: KunModuleHandle,
        buffers: KunBufferNameMapHandle,
        num_stocks: size_t,
        total_time: size_t,
        cur_time: size_t,
        length: size_t,
    );

    // Stream computation
    pub fn kunCreateStream(
        exec: KunExecutorHandle,
        m: KunModuleHandle,
        num_stocks: size_t,
    ) -> KunStreamContextHandle;

    pub fn kunCreateStreamEx(
        exec: KunExecutorHandle,
        m: KunModuleHandle,
        num_stocks: size_t,
        extra_args: *const KunStreamExtraArgs,
        out_handle: *mut KunStreamContextHandle,
    ) -> KunStatus;

    pub fn kunStreamSerializeStates(
        context: KunStreamContextHandle,
        dump_kind: KunStateBufferKind,
        path_or_buffer: *mut c_char,
        size: *mut size_t,
    ) -> KunStatus;

    pub fn kunQueryBufferHandle(context: KunStreamContextHandle, name: *const c_char) -> size_t;

    pub fn kunStreamGetCurrentBuffer(context: KunStreamContextHandle, handle: size_t)
        -> *const f32;

    pub fn kunStreamPushData(context: KunStreamContextHandle, handle: size_t, buffer: *const f32);

    pub fn kunStreamRun(context: KunStreamContextHandle);
    pub fn kunDestoryStream(context: KunStreamContextHandle);
}
