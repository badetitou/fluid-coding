# WASM plugins: the Analysis contract in a module

ADR-0064 R4h. An installed plugin of the **Analysis** port can be a `wasm` module: a core WebAssembly
module the kernel runs in-process with **wasmtime**, with no ambient I/O and hard limits. It speaks the
same JSON-RPC 2.0 messages as a process plugin ([process-plugins.md](./process-plugins.md): `initialize`,
`analysis/results`, `analysis/run`), so an author writes the same handlers for a process or a module. Only
the transport differs: bytes through memory instead of lines through stdio. Reference module (Rust):
`fixtures/wasm/ref-analysis/`, checked in as
`fixtures/wasm/ref-analysis/build/wasm32-unknown-unknown/release/ref_analysis.wasm`.

## Manifest

An installed `.fluid/plugins/<id>/plugin.json` with `"runtime": "wasm"`, `kind` `analysis`, and
`entry`: the module file.

| Key | Meaning |
| --- | --- |
| `entry` | The `.wasm` file, relative to the plugin directory, no spaces. Not absolute, no `..` component, and not a symlink that leaves the directory (as for a process plugin's command). |
| `config.fuel` | Instruction budget of one call, default 2 000 000 000, clamped to 1..100 000 000 000. |
| `config.maxMemoryBytes` | Linear memory cap, default 256 MiB, clamped to 1 MiB..2 GiB. |
| `config.timeoutMs` | Wall-clock limit of one call, default 30000, clamped to 50..600000. |
| `config.maxInputBytes` | Largest request, default 64 MiB, clamped to 1 KiB..256 MiB. |
| `config.maxOutputBytes` | Largest answer, default 8 MiB, clamped to 1 KiB..256 MiB. |

A module file over 32 MiB is refused. A manifest the kernel cannot run stays listed with `bound: false`
and an `unboundReason` in `GET /api/plugins`: no or bad `entry`, entry outside the directory, file
unreadable, does not compile, an import other than `fluid.log`, a missing export, a handshake that does not
match, no results listed.

## ABI

A core module (no WASI, no component model). It exports:

| Export | Signature | Meaning |
| --- | --- | --- |
| `memory` | linear memory | the module's only memory |
| `fluid_alloc` | `(len: i32) -> i32` | a buffer of `len` bytes in `memory`; returns its address |
| `fluid_free` | `(ptr: i32, len: i32)` | gives back a buffer from `fluid_alloc` or a `fluid_call` answer |
| `fluid_call` | `(ptr: i32, len: i32) -> i64` | handles one request, returns the answer |

It may import one function and nothing else:

```wat
(import "fluid" "log" (func (param i32 i32)))   ;; log(ptr, len): UTF-8 text, first 1024 bytes kept
```

`log` goes to the kernel's `tracing` at `debug`. A module that imports any other function (every
`wasi_snapshot_preview1` one included), table, memory or global is refused when the registry builds, and
the import is named in the reason.

One call: the kernel instantiates the module in a fresh store, calls `fluid_alloc(len)`, writes **one
JSON-RPC request** (UTF-8, no trailing newline needed) at the address, calls `fluid_call(ptr, len)`, reads
the answer, and drops the instance. `fluid_call` returns the answer as a packed `u64`:

```
result = (answer_ptr << 32) | answer_len        // both u32, answer is one JSON-RPC response
```

The kernel then calls `fluid_free` on the request and the answer (best effort: the instance is dropped
right after, so nothing persists between calls; **a module is stateless**, as a process is).

## Messages

The same as the process contract, with the same ids: `initialize` is request id `1`, every other call id
`2`. The kernel keeps the `jsonrpc` / `id` / `result` / `error` rules of `process-plugins.md` (an answer
that is not JSON, not JSON-RPC 2.0 or for another id is `process_protocol_error`; a JSON-RPC `error` is
`process_rpc_error`; `analysis/run` must answer `{ state, data }`, else `process_bad_result`).

- `initialize` params `{ protocolVersion: 1, id, kind: "analysis" }`; the module echoes the three. A
  mismatch refuses the module at registry build. Because a module is immutable once compiled, the
  handshake is checked **once per registry build**, not before every call.
- `analysis/results` params `{}`, answers `["<id>.<result>", ...]`; also asked once per registry build.
  Both run under the smaller of `timeoutMs` and 5 s.
- `analysis/run` params as in `process-plugins.md`, except the Model snapshot is **inline**. The module
  cannot open files, so `modelSnapshot` is the snapshot's JSON itself (`{ entities, relations }`,
  `model-core`'s serialization), not a path. The kernel reads the file it already writes per Model version
  and copies it, byte for byte, into the request.
- `reviewState` (optional) is sent inline as in `process-plugins.md` (same shape, omitted when there is no
  review target). It counts toward `maxInputBytes`; over the cap the call fails with `wasm_input`. It is
  read-only and the kernel does not truncate it.

```json
{"jsonrpc":"2.0","id":2,"method":"analysis/run","params":{
  "result":"refwasm.report","root":"/work/repo","base":"main",
  "changedPaths":["src/a.rs"],"modelSnapshot":{"entities":[],"relations":[]}}}
{"jsonrpc":"2.0","id":2,"result":{"state":"ready","data":{}}}
```

- `analysis/inspect` (optional, ADR-0067) is the entity-section call of
  [process-plugins.md](./process-plugins.md#entity-sections-analysisinspect-optional-adr-0067), asked only
  when the manifest declares `inspect.sections`. Params `{ section, key, kind, root, generation,
  modelSnapshot }` with the snapshot **inline** as for `analysis/run`; it runs under the same fuel, memory,
  deadline, size caps and call slots, and answers `{ state, data }`. A limit or trap is that section's
  `failed` with the `wasm_*` code; a module that does not know the method answers `-32601`
  (`unsupported`). The reference module answers a `metrics` section (`kinds`).

While the Model is indexing or failed the kernel answers the state itself and does not run the module.
The result is served at `GET /api/analysis/{id}/{result}` as `{ state, data }`, exactly as for a process.
`data` may follow the optional `metrics` or `table` display shape of
[process-plugins.md](./process-plugins.md#display-shapes-optional); the reference module answers a `table`
(entity counts per kind) and the reference process plugin a `metrics`.

## Limits and errors

A call has fuel, a memory cap, an epoch deadline and size caps. Each exceed is a typed `AnalysisError`
with a stable `code`, a 500 at the route, and a `warn` in the log; the server keeps serving.

| Code | Cause |
| --- | --- |
| `wasm_fuel` | the call used more than `fuel` instructions (an infinite loop ends here) |
| `wasm_memory` | the module needed more than `maxMemoryBytes`: a refused `memory.grow` that it then trapped on, or a declared minimum over the cap |
| `wasm_timeout` | the call ran past `timeoutMs` (wall clock, 10 ms granularity) |
| `wasm_input` | the request is over `maxInputBytes`; the module did not run |
| `wasm_output` | the answer is over `maxOutputBytes` |
| `wasm_trap` | the module trapped (`unreachable`, out of bounds, divide by zero, stack overflow, ...) |
| `wasm_abi` | a missing or mistyped export, or an address and length outside the module's memory |
| `wasm_busy` | 8 calls already run and none freed within 5 s; nothing was started |
| `process_protocol_error`, `process_rpc_error`, `process_bad_result` | the message layer, as in `process-plugins.md` |

`wasm_module` is not a call error: it is the reason of an unbound listing (the module was refused when
the registry built).

How the limits are enforced: fuel is wasmtime fuel (`consume_fuel`), the memory cap is `StoreLimits` (one
instance, one memory, a bounded table), the deadline is epoch interruption driven by one shared ticker
thread, and the output length is checked against the cap before a byte is copied. The module is compiled
once per registry build and shared; each call gets a fresh `Store`, on the blocking pool. The memory cap
bounds the module, not the kernel's copy of the request and answer, which the two size caps bound.

## Writing a plugin

Export the four functions, answer the three methods, keep the module stateless. In Rust, build a `cdylib`
for `wasm32-unknown-unknown` with `serde_json` (see `fixtures/wasm/ref-analysis/src/lib.rs`, about 100
lines). Allocate with a boxed slice of exactly `len` bytes so `fluid_free` can give it back with the same
number.

Rebuild the reference module after changing it, then commit the new `.wasm` (it is tracked even though
`build/` is ignored):

```sh
bash fixtures/wasm/build.sh   # cargo build --release --locked --target wasm32-unknown-unknown
```

Requires `rustup target add wasm32-unknown-unknown`. The kernel's tests use the checked-in file, plus small
hand-written WAT modules for each limit and refusal.
