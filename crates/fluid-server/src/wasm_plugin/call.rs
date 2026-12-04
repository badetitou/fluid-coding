//! One call into a module (docs/contracts/wasm-plugins.md): a fresh `Store` with its fuel, memory cap
//! and epoch deadline; the request copied in through `fluid_alloc`; `fluid_call` run; the answer
//! copied out under the output cap. Whatever happens the `Store`, and with it the instance, is dropped.

use serde_json::Value;
use wasmtime::{
    Instance, Memory, ResourceLimiter, Store, StoreLimits, StoreLimitsBuilder, Trap, TypedFunc,
    WasmParams, WasmResults,
};

use super::{
    error::WasmError,
    module::{Inner, TICK, WasmModule},
    spec::WasmLimits,
};
use crate::process_plugin::{error::Redactor, message::decode_response};

/// Characters of a trap message kept.
const TRAP_CHARS: usize = 300;

/// What the `Store` carries: the plugin's id for logs and its memory limiter.
pub(crate) struct Host {
    pub(super) plugin: String,
    limiter: Limiter,
}

/// `StoreLimits` that also remembers it said no, so a module that traps after a refused `memory.grow`
/// is reported as a memory fault, not as an anonymous trap.
struct Limiter {
    inner: StoreLimits,
    denied: bool,
}

impl ResourceLimiter for Limiter {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let allowed = self.inner.memory_growing(current, desired, maximum)?;
        self.denied |= !allowed;
        Ok(allowed)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.inner.table_growing(current, desired, maximum)
    }
}

/// Why the run stopped: the engine said so (a trap, a refused instantiation), or the ABI was broken.
enum Stop {
    Engine(wasmtime::Error),
    Fault(WasmError),
}

impl From<wasmtime::Error> for Stop {
    fn from(error: wasmtime::Error) -> Self {
        Self::Engine(error)
    }
}

impl From<WasmError> for Stop {
    fn from(error: WasmError) -> Self {
        Self::Fault(error)
    }
}

fn typed<P: WasmParams, R: WasmResults>(
    instance: &Instance,
    store: &mut Store<Host>,
    name: &str,
) -> Result<TypedFunc<P, R>, Stop> {
    instance.get_typed_func(store, name).map_err(|error| {
        WasmError::abi(format!("export `{name}` is missing or mistyped: {error}")).into()
    })
}

/// `range` of the module's memory, or an ABI fault naming `what`.
fn slice<'a>(
    memory: &Memory,
    store: &'a Store<Host>,
    ptr: u32,
    len: usize,
    what: &str,
) -> Result<&'a [u8], Stop> {
    let start = ptr as usize;
    start
        .checked_add(len)
        .and_then(|end| memory.data(store).get(start..end))
        .ok_or_else(|| WasmError::abi(format!("{what} is outside the module's memory")).into())
}

fn exchange(
    inner: &Inner,
    limits: &WasmLimits,
    store: &mut Store<Host>,
    request: &[u8],
) -> Result<Vec<u8>, Stop> {
    let instance = inner.linker.instantiate(&mut *store, &inner.module)?;
    let memory = instance
        .get_memory(&mut *store, "memory")
        .ok_or_else(|| WasmError::abi("no `memory` export"))?;
    let alloc = typed::<i32, i32>(&instance, store, "fluid_alloc")?;
    let free = typed::<(i32, i32), ()>(&instance, store, "fluid_free")?;
    let entry = typed::<(i32, i32), i64>(&instance, store, "fluid_call")?;
    // The caps keep every length inside i32.
    let len = i32::try_from(request.len()).map_err(|_| WasmError::Input {
        limit: limits.max_input,
    })?;
    let input = alloc.call(&mut *store, len)?;
    memory
        .write(&mut *store, input as u32 as usize, request)
        .map_err(|_| WasmError::abi("`fluid_alloc` returned a buffer outside the memory"))?;
    let packed = entry.call(&mut *store, (input, len))? as u64;
    // The answer is `ptr << 32 | len`.
    let (ptr, out_len) = ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as usize);
    if out_len > limits.max_output {
        return Err(WasmError::Output {
            limit: limits.max_output,
            got: out_len,
        }
        .into());
    }
    let answer = slice(&memory, store, ptr, out_len, "the answer")?.to_vec();
    // Courtesy to a module that reuses its instance; the store is dropped right after, so a failure
    // here changes nothing.
    let _ = free.call(&mut *store, (input, len));
    let _ = free.call(&mut *store, (ptr as i32, out_len as i32));
    Ok(answer)
}

fn classify(limits: &WasmLimits, store: &Store<Host>, stop: Stop) -> WasmError {
    let error = match stop {
        Stop::Fault(fault) => return fault,
        Stop::Engine(error) => error,
    };
    match error.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => WasmError::Fuel {
            budget: limits.fuel,
        },
        Some(Trap::Interrupt) => WasmError::Timeout {
            millis: u64::try_from(limits.timeout.as_millis()).unwrap_or(u64::MAX),
        },
        _ if store.data().limiter.denied => WasmError::Memory {
            limit: limits.memory,
        },
        _ => WasmError::Trap {
            message: error.to_string().chars().take(TRAP_CHARS).collect(),
        },
    }
}

impl WasmModule {
    /// Runs the module once on `request` under `limits`, and returns what it answered. Blocking.
    pub(crate) fn call(&self, request: &[u8], limits: &WasmLimits) -> Result<Vec<u8>, WasmError> {
        let inner = &self.inner;
        if request.len() > limits.max_input {
            return Err(WasmError::Input {
                limit: limits.max_input,
            });
        }
        let host = Host {
            plugin: inner.id.clone(),
            limiter: Limiter {
                inner: StoreLimitsBuilder::new()
                    .memory_size(limits.memory)
                    .instances(1)
                    .memories(1)
                    .tables(4)
                    .table_elements(100_000)
                    .build(),
                denied: false,
            },
        };
        let mut store = Store::new(&inner.engine, host);
        store.limiter(|host| &mut host.limiter);
        store
            .set_fuel(limits.fuel)
            .map_err(|error| WasmError::abi(format!("cannot set the fuel: {error}")))?;
        let ticks = limits.timeout.as_millis().div_ceil(TICK.as_millis()).max(1);
        store.set_epoch_deadline(u64::try_from(ticks).unwrap_or(u64::MAX));
        let outcome = exchange(inner, limits, &mut store, request)
            .map_err(|stop| classify(limits, &store, stop));
        if let Err(error) = &outcome {
            tracing::warn!(plugin = %inner.id, code = error.code(), %error, "wasm plugin call failed");
        }
        outcome
    }

    /// `call`, with the answer decoded by the shared message layer as the response to request `id`.
    pub(crate) fn rpc(
        &self,
        id: u64,
        request: &[u8],
        limits: &WasmLimits,
    ) -> Result<Value, WasmError> {
        let answer = self.call(request, limits)?;
        Ok(decode_response(&answer, id, &Redactor::default())?)
    }
}
