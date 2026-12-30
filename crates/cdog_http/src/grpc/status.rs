//! gRPC status codes and the HTTP status codes they correspond to (as in
//! `google/rpc/code.proto`, which gateways use).

/// The call succeeded.
pub(super) const OK: u32 = 0;
/// The server has no such service or method.
pub(super) const UNIMPLEMENTED: u32 = 12;

/// Name and HTTP status of each code, by number.
const CODES: [(&str, u16); 17] = [
    ("OK", 200),
    ("CANCELLED", 499),
    ("UNKNOWN", 500),
    ("INVALID_ARGUMENT", 400),
    ("DEADLINE_EXCEEDED", 504),
    ("NOT_FOUND", 404),
    ("ALREADY_EXISTS", 409),
    ("PERMISSION_DENIED", 403),
    ("RESOURCE_EXHAUSTED", 429),
    ("FAILED_PRECONDITION", 400),
    ("ABORTED", 409),
    ("OUT_OF_RANGE", 400),
    ("UNIMPLEMENTED", 501),
    ("INTERNAL", 500),
    ("UNAVAILABLE", 503),
    ("DATA_LOSS", 500),
    ("UNAUTHENTICATED", 401),
];
/// Codes the standard does not define count as this one.
const UNKNOWN: (&str, u16) = CODES[2];

fn entry(code: u32) -> (&'static str, u16) {
    usize::try_from(code)
        .ok()
        .and_then(|index| CODES.get(index).copied())
        .unwrap_or(UNKNOWN)
}

/// The name of a code, e.g. `NOT_FOUND`.
pub(super) fn name(code: u32) -> &'static str {
    entry(code).0
}

/// The HTTP status that means the same.
pub(super) fn to_http(code: u32) -> u16 {
    entry(code).1
}
