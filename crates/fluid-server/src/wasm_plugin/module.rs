//! One compiled plugin module: loaded and validated once (a registry build), then instantiated in a
//! fresh `Store` per call (`call.rs`). One shared engine serves every module; a small thread ticks its
//! epoch so a call's wall-clock deadline is a number of ticks.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use wasmtime::{Caller, Config, Engine, Extern, Linker, Module, ValType};

use super::{
    call::Host,
    error::WasmError,
    spec::{MAX_MODULE_BYTES, WasmLimits, WasmSpec},
};

/// The only import a module may declare: `fluid.log(ptr: i32, len: i32)`.
pub(crate) const LOG_MODULE: &str = "fluid";
pub(crate) const LOG_NAME: &str = "log";
/// Bytes of a `log` message kept.
const LOG_BYTES: usize = 1024;
/// Granularity of the wall-clock deadline: the epoch advances this often.
pub(super) const TICK: Duration = Duration::from_millis(10);

pub(super) struct Inner {
    pub(super) id: String,
    pub(super) engine: Engine,
    pub(super) module: Module,
    pub(super) linker: Linker<Host>,
    pub(super) limits: WasmLimits,
}

/// A validated module. Cloning shares the compiled code.
#[derive(Clone)]
pub(crate) struct WasmModule {
    pub(super) inner: Arc<Inner>,
}

fn shared_engine() -> Result<Engine, WasmError> {
    static ENGINE: OnceLock<Result<Engine, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let mut config = Config::new();
            config.consume_fuel(true).epoch_interruption(true);
            let engine = Engine::new(&config).map_err(|error| error.to_string())?;
            let ticking = engine.clone();
            std::thread::Builder::new()
                .name("fluid-wasm-epoch".into())
                .spawn(move || {
                    loop {
                        std::thread::sleep(TICK);
                        ticking.increment_epoch();
                    }
                })
                .map_err(|error| format!("cannot start the epoch thread: {error}"))?;
            Ok(engine)
        })
        .clone()
        .map_err(|reason| WasmError::Module {
            reason: format!("the WASM engine cannot start: {reason}"),
        })
}

/// A module may import `fluid.log(i32, i32)` and nothing else: no WASI, no host function that could
/// reach a file, the network or the clock.
fn check_imports(module: &Module) -> Result<(), WasmError> {
    for import in module.imports() {
        let allowed = import.module() == LOG_MODULE
            && import.name() == LOG_NAME
            && import.ty().func().is_some_and(|func| {
                let mut params = func.params();
                matches!(
                    (
                        params.next(),
                        params.next(),
                        params.next(),
                        func.results().len()
                    ),
                    (Some(ValType::I32), Some(ValType::I32), None, 0)
                )
            });
        if !allowed {
            return Err(WasmError::Module {
                reason: format!(
                    "it imports `{}.{}`; only `{LOG_MODULE}.{LOG_NAME}(i32, i32)` is allowed",
                    import.module(),
                    import.name()
                ),
            });
        }
    }
    Ok(())
}

fn linker(engine: &Engine) -> Result<Linker<Host>, WasmError> {
    let mut linker = Linker::new(engine);
    linker
        .func_wrap(
            LOG_MODULE,
            LOG_NAME,
            |mut caller: Caller<'_, Host>, ptr: i32, len: i32| {
                let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
                    return;
                };
                let (Ok(start), Ok(len)) = (usize::try_from(ptr), usize::try_from(len)) else {
                    return;
                };
                let Some(bytes) = start
                    .checked_add(len.min(LOG_BYTES))
                    .and_then(|end| memory.data(&caller).get(start..end))
                else {
                    return;
                };
                let text = String::from_utf8_lossy(bytes).into_owned();
                tracing::debug!(plugin = %caller.data().plugin, %text, "wasm plugin log");
            },
        )
        .map_err(|error| WasmError::Module {
            reason: format!("cannot define the log import: {error}"),
        })?;
    Ok(linker)
}

impl WasmModule {
    /// Reads, compiles and validates the module of `spec`. Blocking: the registry build runs it on
    /// its discovery thread.
    pub(crate) fn load(spec: &WasmSpec) -> Result<Self, WasmError> {
        let refuse = |reason: String| WasmError::Module { reason };
        let size = std::fs::metadata(&spec.path)
            .map_err(|error| refuse(format!("cannot read `{}`: {error}", spec.path.display())))?
            .len();
        if size > MAX_MODULE_BYTES {
            return Err(refuse(format!(
                "`{}` is {size} bytes, over the {MAX_MODULE_BYTES} cap",
                spec.path.display()
            )));
        }
        let bytes = std::fs::read(&spec.path)
            .map_err(|error| refuse(format!("cannot read `{}`: {error}", spec.path.display())))?;
        let engine = shared_engine()?;
        let module = Module::new(&engine, &bytes)
            .map_err(|error| refuse(format!("it does not compile: {error}")))?;
        check_imports(&module)?;
        let linker = linker(&engine)?;
        Ok(Self {
            inner: Arc::new(Inner {
                id: spec.id.clone(),
                engine,
                module,
                linker,
                limits: spec.limits.clone(),
            }),
        })
    }

    pub(crate) fn limits(&self) -> &WasmLimits {
        &self.inner.limits
    }
}
