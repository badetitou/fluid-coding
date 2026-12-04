//! The JSON-RPC 2.0 message layer of the plugin contract, shared by every transport: the stdio client
//! (`client.rs`) and the WASM host (`wasm_plugin`). It builds requests, checks the `initialize` answer,
//! turns one response line into a `result` or a typed error, and reads the two Analysis answers
//! (`analysis/results`, `analysis/run`). A transport adds how bytes travel and its own limits.

use fluid_core::PluginResult;
use serde::Serialize;
use serde_json::{Value, json};

use super::error::{ProcessError, Redactor};

/// The contract version both sides must name in the handshake.
pub(crate) const PROTOCOL_VERSION: u64 = 1;
/// Request id of `initialize`.
pub(crate) const HANDSHAKE_ID: u64 = 1;
/// Request id of the call that follows it.
pub(crate) const CALL_ID: u64 = 2;
/// Characters of a plugin's error message kept in an error.
pub(crate) const MESSAGE_CHARS: usize = 400;

pub(crate) fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

/// A request whose params are any serializable value (a `RawValue` inside is copied as is), as bytes.
pub(crate) fn request_bytes<P: Serialize>(
    id: u64,
    method: &str,
    params: &P,
) -> Result<Vec<u8>, ProcessError> {
    #[derive(Serialize)]
    struct Request<'a, P> {
        jsonrpc: &'static str,
        id: u64,
        method: &'a str,
        params: &'a P,
    }
    serde_json::to_vec(&Request {
        jsonrpc: "2.0",
        id,
        method,
        params,
    })
    .map_err(|error| ProcessError::Io {
        message: format!("cannot encode the request: {error}"),
    })
}

/// The params of `initialize`: who the kernel believes it is talking to.
pub(crate) fn hello(id: &str, kind: &str) -> Value {
    json!({ "protocolVersion": PROTOCOL_VERSION, "id": id, "kind": kind })
}

/// The plugin must echo its protocol version, its manifest id and its port kind.
pub(crate) fn check_handshake(id: &str, kind: &str, reply: &Value) -> Result<(), ProcessError> {
    let got = |field: &str| match reply.get(field) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => "(missing)".into(),
    };
    let version = PROTOCOL_VERSION.to_string();
    let fields: [(&'static str, &str); 3] = [
        ("protocolVersion", version.as_str()),
        ("id", id),
        ("kind", kind),
    ];
    for (field, expected) in fields {
        let got = got(field);
        if got != expected {
            return Err(ProcessError::Handshake {
                field,
                expected: expected.to_string(),
                got: got.chars().take(80).collect(),
            });
        }
    }
    Ok(())
}

/// The `result` of the response `line` to request `id`. A line that is not JSON, not JSON-RPC 2.0 or
/// the response to another request is a protocol error; a JSON-RPC `error` is an `Rpc` error.
pub(crate) fn decode_response(
    line: &[u8],
    id: u64,
    redactor: &Redactor,
) -> Result<Value, ProcessError> {
    let protocol = |reason: &str| ProcessError::protocol(redactor, reason, line);
    let message: Value = serde_json::from_slice(line).map_err(|_| protocol("not a JSON line"))?;
    if message.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(protocol("not a JSON-RPC 2.0 message"));
    }
    if message.get("id").and_then(Value::as_u64) != Some(id) {
        return Err(protocol(&format!("not the response to request {id}")));
    }
    if let Some(error) = message.get("error") {
        let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
        let text = error.get("message").and_then(Value::as_str).unwrap_or("");
        return Err(ProcessError::Rpc {
            code,
            message: tail(&redactor.apply(text), MESSAGE_CHARS),
        });
    }
    message
        .get("result")
        .cloned()
        .ok_or_else(|| protocol("neither `result` nor `error`"))
}

/// The last `chars` characters of `text`.
pub(crate) fn tail(text: &str, chars: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(chars)).collect()
}

/// `analysis/results` answers an array of `<id>.<result>` names. `Err` is why the plugin stays unbound.
pub(crate) fn parse_results(id: &str, reply: &Value) -> Result<Vec<String>, String> {
    let names: Vec<String> = serde_json::from_value(reply.clone())
        .map_err(|_| "`analysis/results` must answer an array of strings".to_string())?;
    let prefix = format!("{id}.");
    match names
        .iter()
        .find(|name| !name.starts_with(&prefix) || name.len() == prefix.len())
    {
        Some(name) => Err(format!(
            "it offers `{name}`, which is not of the form `{id}.<result>`"
        )),
        None => Ok(names),
    }
}

/// `analysis/run` answers `{ state, data }`.
pub(crate) fn parse_run(reply: Value) -> Result<PluginResult, ProcessError> {
    serde_json::from_value(reply).map_err(|error| ProcessError::BadResult {
        message: format!("`analysis/run` must answer {{ state, data }}: {error}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::value::RawValue;

    #[test]
    fn a_response_is_its_result_an_rpc_error_or_a_protocol_error() {
        let redactor = Redactor::default();
        let ok = br#"{"jsonrpc":"2.0","id":2,"result":{"a":1}}"#;
        assert_eq!(decode_response(ok, 2, &redactor), Ok(json!({ "a": 1 })));
        let other = decode_response(ok, 1, &redactor).expect_err("another id");
        assert_eq!(other.code(), "process_protocol_error");
        let rpc = br#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"nope"}}"#;
        assert!(decode_response(rpc, 2, &redactor).is_err_and(|e| e.is_method_not_found()));
        assert!(decode_response(b"not json", 2, &redactor).is_err());
    }

    #[test]
    fn the_request_bytes_carry_a_raw_value_untouched() {
        #[derive(Serialize)]
        struct Params<'a> {
            m: &'a RawValue,
        }
        let raw = RawValue::from_string("{ \"x\" :  1 }".into()).expect("raw");
        let bytes = request_bytes(2, "analysis/run", &Params { m: &raw }).expect("bytes");
        let text = String::from_utf8(bytes).expect("utf8");
        assert!(text.contains("{ \"x\" :  1 }"), "{text}");
        let value: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(value["params"]["m"], json!({ "x": 1 }));
        assert_eq!(value["id"], 2);
    }
}
