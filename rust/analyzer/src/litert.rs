//! Runs a model with LiteRT. The library is in the app already, because MediaPipe needs it, so it
//! is opened when needed instead of being linked. Written after the C headers of LiteRT 2.4.2,
//! which is the version MediaPipe 1.5.0 brings along.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::Arc;

type Ptr = *mut c_void;
type Status = c_int;

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> Ptr;
    fn dlsym(library: Ptr, name: *const c_char) -> Ptr;
}
const RTLD_NOW: c_int = 2;

const CPU: c_int = 1;
const FLOAT32: c_int = 1;
/// LiteRT wants host memory on this boundary.
const ALIGNMENT: usize = 64;
/// XNNPACK may read a little past the end.
const SPARE: usize = 128;

#[repr(C)]
struct TensorType {
    element: c_int,
    /// 7 bits of rank, then one that says whether there are strides.
    rank: u32,
    dimensions: [i32; 8],
    strides: [u32; 8],
}

macro_rules! api {
    ($($field:ident: $name:literal fn($($arg:ty),*) $(-> $out:ty)?;)*) => {
        struct Api { $($field: unsafe extern "C" fn($($arg),*) $(-> $out)?,)* }

        impl Api {
            fn open(path: &CStr) -> Result<Self, String> {
                // SAFETY: opens a library that has no harmful start-up code.
                let library = unsafe { dlopen(path.as_ptr(), RTLD_NOW) };
                if library.is_null() {
                    return Err(format!("{path:?} cannot be opened"));
                }
                Ok(Self {
                    $($field: {
                        // SAFETY: the name ends with a zero.
                        let f = unsafe { dlsym(library, concat!($name, "\0").as_ptr().cast()) };
                        if f.is_null() {
                            return Err(concat!($name, " is missing").into());
                        }
                        // SAFETY: this is how the C headers declare the function.
                        unsafe { std::mem::transmute::<Ptr, unsafe extern "C" fn($($arg),*) $(-> $out)?>(f) }
                    },)*
                })
            }
        }
    };
}

api! {
    create_environment: "LiteRtCreateEnvironment" fn(c_int, *const c_void, *mut Ptr) -> Status;
    destroy_environment: "LiteRtDestroyEnvironment" fn(Ptr);
    create_model: "LiteRtCreateModelFromBuffer" fn(Ptr, *const c_void, usize, *mut Ptr) -> Status;
    destroy_model: "LiteRtDestroyModel" fn(Ptr);
    create_options: "LiteRtCreateOptions" fn(*mut Ptr) -> Status;
    destroy_options: "LiteRtDestroyOptions" fn(Ptr);
    set_accelerators: "LiteRtSetOptionsHardwareAccelerators" fn(Ptr, c_int) -> Status;
    create_opaque: "LiteRtCreateOpaqueOptions"
        fn(*const c_char, Ptr, unsafe extern "C" fn(Ptr), *mut Ptr) -> Status;
    add_opaque: "LiteRtAddOpaqueOptions" fn(Ptr, Ptr) -> Status;
    compile: "LiteRtCreateCompiledModel" fn(Ptr, Ptr, Ptr, *mut Ptr) -> Status;
    destroy_compiled: "LiteRtDestroyCompiledModel" fn(Ptr);
    create_buffer: "LiteRtCreateTensorBufferFromHostMemory"
        fn(*const TensorType, Ptr, usize, Option<unsafe extern "C" fn(Ptr)>, *mut Ptr) -> Status;
    destroy_buffer: "LiteRtDestroyTensorBuffer" fn(Ptr);
    run: "LiteRtRunCompiledModel" fn(Ptr, usize, usize, *mut Ptr, usize, *mut Ptr) -> Status;
}

fn check(status: Status, what: &str) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!("{what}: LiteRT error {status}"))
    }
}

/// The opened library.
pub struct Runtime {
    api: Api,
    environment: Ptr,
}

// SAFETY: an environment may be used from any thread; models hold it only to be created and freed.
unsafe impl Send for Runtime {}
// SAFETY: as above.
unsafe impl Sync for Runtime {}

impl Runtime {
    pub fn open(path: &str) -> Result<Arc<Self>, String> {
        let api = Api::open(&CString::new(path).map_err(|e| e.to_string())?)?;
        let mut environment = null_mut();
        // SAFETY: no options, and a place for the result.
        let status = unsafe { (api.create_environment)(0, null(), &mut environment) };
        check(status, "environment")?;
        Ok(Arc::new(Self { api, environment }))
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: every model holds the runtime, so none is left.
        unsafe { (self.api.destroy_environment)(self.environment) }
    }
}

/// Numbers that go into or come out of a model.
struct Tensor {
    data: *mut f32,
    len: usize,
    layout: Layout,
    handle: Ptr,
}

impl Tensor {
    fn new(api: &Api, shape: &[i32]) -> Result<Self, String> {
        let len = shape.iter().product::<i32>() as usize;
        let bytes = (len * size_of::<f32>()).next_multiple_of(ALIGNMENT);
        let layout =
            Layout::from_size_align(bytes + SPARE, ALIGNMENT).map_err(|e| e.to_string())?;
        // SAFETY: the size is not zero.
        let data = unsafe { alloc_zeroed(layout) }.cast::<f32>();
        if data.is_null() {
            handle_alloc_error(layout);
        }
        let mut dimensions = [0; 8];
        dimensions[..shape.len()].copy_from_slice(shape);
        let kind = TensorType {
            element: FLOAT32,
            rank: shape.len() as u32,
            dimensions,
            strides: [0; 8],
        };
        let mut out = Self {
            data,
            len,
            layout,
            handle: null_mut(),
        };
        // SAFETY: the memory outlives the handle, see `Drop` for `Model`.
        let status = unsafe {
            (api.create_buffer)(
                &kind,
                data.cast(),
                len * size_of::<f32>(),
                None,
                &mut out.handle,
            )
        };
        check(status, "buffer")?;
        Ok(out)
    }
}

impl Drop for Tensor {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout.
        unsafe { dealloc(self.data.cast(), self.layout) }
    }
}

/// A model ready to run, with 32-bit numbers in and out.
pub struct Model {
    runtime: Arc<Runtime>,
    compiled: Ptr,
    model: Ptr,
    input: Tensor,
    outputs: Vec<Tensor>,
    handles: Vec<Ptr>,
    /// LiteRT reads the weights from here.
    _bytes: Vec<u64>,
}

// SAFETY: only used through `&mut`, by one thread at a time.
unsafe impl Send for Model {}

unsafe extern "C" fn free_text(text: Ptr) {
    // SAFETY: made by `CString::into_raw` below.
    drop(unsafe { CString::from_raw(text.cast()) });
}

impl Model {
    /// The shapes have to be those of the model.
    pub fn new(
        runtime: &Arc<Runtime>,
        bytes: &[u8],
        threads: usize,
        input: &[i32],
        outputs: &[&[i32]],
    ) -> Result<Self, String> {
        let api = &runtime.api;
        let mut copy = vec![0u64; bytes.len().div_ceil(8)];
        // SAFETY: at least as long, and any bytes make valid numbers.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), copy.as_mut_ptr().cast(), bytes.len());
        }
        let input = Tensor::new(api, input)?;
        let outputs = outputs
            .iter()
            .map(|s| Tensor::new(api, s))
            .collect::<Result<Vec<_>, _>>()?;
        let handles = outputs.iter().map(|t| t.handle).collect();
        // From here on `Drop` cleans up, whatever goes wrong.
        let mut out = Self {
            runtime: runtime.clone(),
            compiled: null_mut(),
            model: null_mut(),
            input,
            outputs,
            handles,
            _bytes: copy,
        };
        let environment = runtime.environment;
        // SAFETY: all pointers are valid, and the bytes stay where they are.
        unsafe {
            let status = (api.create_model)(
                environment,
                out._bytes.as_ptr().cast(),
                bytes.len(),
                &mut out.model,
            );
            check(status, "model")?;
            let mut options = null_mut();
            check((api.create_options)(&mut options), "options")?;
            let done = (|| {
                check((api.set_accelerators)(options, CPU), "processor")?;
                let text = CString::new(format!("num_threads = {threads}\n")).expect("no zeros");
                let text = text.into_raw().cast();
                let mut extra = null_mut();
                let status = (api.create_opaque)(c"xnnpack".as_ptr(), text, free_text, &mut extra);
                check(status, "threads")?;
                check((api.add_opaque)(options, extra), "threads")?;
                let status = (api.compile)(environment, out.model, options, &mut out.compiled);
                check(status, "compiling")
            })();
            (api.destroy_options)(options);
            done?;
        }
        Ok(out)
    }

    pub fn input(&mut self) -> &mut [f32] {
        // SAFETY: allocated with this length, and nothing runs meanwhile.
        unsafe { std::slice::from_raw_parts_mut(self.input.data, self.input.len) }
    }

    pub fn output(&self, i: usize) -> &[f32] {
        let t = &self.outputs[i];
        // SAFETY: as above.
        unsafe { std::slice::from_raw_parts(t.data, t.len) }
    }

    pub fn run(&mut self) -> Result<(), String> {
        let mut input = self.input.handle;
        // SAFETY: one input and as many outputs as handles.
        let status = unsafe {
            (self.runtime.api.run)(
                self.compiled,
                0,
                1,
                &mut input,
                self.handles.len(),
                self.handles.as_mut_ptr(),
            )
        };
        check(status, "running")
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let api = &self.runtime.api;
        // SAFETY: nothing uses these any more. The memory of the tensors is freed after this.
        unsafe {
            if !self.compiled.is_null() {
                (api.destroy_compiled)(self.compiled);
            }
            for t in self.outputs.iter().chain([&self.input]) {
                (api.destroy_buffer)(t.handle);
            }
            if !self.model.is_null() {
                (api.destroy_model)(self.model);
            }
        }
    }
}
