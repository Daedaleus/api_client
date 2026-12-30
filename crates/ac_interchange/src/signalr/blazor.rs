//! The calls between a Blazor Server app and its page. Their arguments have
//! no names in the messages; these are the ones in Blazor's source
//! (`ComponentHub.cs`, `CircuitManager.ts`, `RemoteJSRuntime.cs`). The
//! protocol is internal to Blazor: what does not fit is left as it is.

use serde_json::{Map, Value};

use super::hub::binary_of;
use super::render_batch;

/// How an argument is written.
#[derive(Clone, Copy)]
enum Form {
    Plain,
    /// JSON in a string.
    Json,
    /// A render batch in binary form.
    Batch,
}

use Form::{Batch, Json, Plain};

/// The arguments of a call, in order.
type Arguments = &'static [(&'static str, Form)];

/// Names the arguments of a call of Blazor and takes apart what is packed in
/// them; those of other hubs stay a list.
pub(super) fn explain(target: &str, arguments: &mut Value) {
    let Some(known) = arguments_of(target) else {
        return;
    };
    let Value::Array(values) = arguments else {
        return;
    };
    // Older versions send fewer arguments; more are of a version not known.
    if values.is_empty() || values.len() > known.len() {
        return;
    }
    let named: Map<String, Value> = known
        .iter()
        .zip(std::mem::take(values))
        .map(|((name, form), value)| ((*name).to_owned(), unpack(*form, value)))
        .collect();
    *arguments = Value::Object(named);
}

/// The event, method or script function of an explained call.
pub(super) fn about(arguments: &Value) -> Option<String> {
    arguments
        .pointer("/args/0/eventName")
        .or_else(|| arguments.get("methodIdentifier"))
        .or_else(|| arguments.get("identifier"))?
        .as_str()
        .map(str::to_owned)
}

fn unpack(form: Form, value: Value) -> Value {
    let unpacked = match form {
        Plain => None,
        Json => value
            .as_str()
            .and_then(|text| serde_json::from_str(text).ok()),
        Batch => binary_of(&value).and_then(|bytes| render_batch::read(&bytes)),
    };
    unpacked.unwrap_or(value)
}

fn arguments_of(target: &str) -> Option<Arguments> {
    from_page(target).or_else(|| from_server(target))
}

fn from_page(target: &str) -> Option<Arguments> {
    Some(match target {
        "StartCircuit" => &[
            ("baseUri", Plain),
            ("uri", Plain),
            ("componentRecords", Json),
            ("applicationState", Plain),
        ],
        "ConnectCircuit" => &[("circuitId", Plain)],
        "ResumeCircuit" => &[
            ("circuitId", Plain),
            ("baseUri", Plain),
            ("uri", Plain),
            ("rootComponents", Json),
            ("applicationState", Plain),
        ],
        "UpdateRootComponents" => &[("operations", Json), ("applicationState", Plain)],
        // Events of the page arrive this way: `DispatchEventAsync`.
        "BeginInvokeDotNetFromJS" => &[
            ("callId", Plain),
            ("assemblyName", Plain),
            ("methodIdentifier", Plain),
            ("dotNetObjectId", Plain),
            ("args", Json),
        ],
        "EndInvokeJSFromDotNet" => &[
            ("asyncHandle", Plain),
            ("succeeded", Plain),
            ("arguments", Json),
        ],
        "ReceiveByteArray" => &[("id", Plain), ("data", Plain)],
        "ReceiveJSDataChunk" => &[
            ("streamId", Plain),
            ("chunkId", Plain),
            ("chunk", Plain),
            ("error", Plain),
        ],
        "OnRenderCompleted" => &[("renderId", Plain), ("error", Plain)],
        "OnLocationChanged" => &[("uri", Plain), ("state", Plain), ("intercepted", Plain)],
        "OnLocationChanging" => &[
            ("callId", Plain),
            ("uri", Plain),
            ("state", Plain),
            ("intercepted", Plain),
        ],
        _ => return None,
    })
}

fn from_server(target: &str) -> Option<Arguments> {
    Some(match target {
        "JS.AttachComponent" => &[("componentId", Plain), ("selector", Plain)],
        "JS.BeginInvokeJS" => &[
            ("asyncHandle", Plain),
            ("identifier", Plain),
            ("args", Json),
            ("resultType", Plain),
            ("targetInstanceId", Plain),
            ("callType", Plain),
        ],
        "JS.EndInvokeDotNet" => &[("callId", Plain), ("success", Plain), ("result", Json)],
        "JS.ReceiveByteArray" => &[("id", Plain), ("data", Plain)],
        "JS.BeginTransmitStream" => &[("streamId", Plain)],
        "JS.SavePersistedState" => &[
            ("circuitId", Plain),
            ("components", Json),
            ("applicationState", Plain),
        ],
        "JS.RenderBatch" => &[("batchId", Plain), ("batch", Batch)],
        "JS.EndUpdateRootComponents" => &[("batchId", Plain)],
        "JS.EndLocationChanging" => &[("callId", Plain), ("shouldContinue", Plain)],
        "JS.Error" => &[("error", Plain)],
        _ => return None,
    })
}
