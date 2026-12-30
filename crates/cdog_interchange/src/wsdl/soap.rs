//! Names of the SOAP protocol, and the envelope around a message.

use std::fmt::Write as _;

use cdog_domain::collection::{Body, HeaderEntry};
use cdog_domain::exchange::Header;
use cdog_domain::protocol::header;

const ENVELOPE_11: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const ENVELOPE_12: &str = "http://www.w3.org/2003/05/soap-envelope";
const BINDING_11: &str = "http://schemas.xmlsoap.org/wsdl/soap/";
const BINDING_12: &str = "http://schemas.xmlsoap.org/wsdl/soap12/";
/// Types of the outdated encoded style, e.g. `soapenc:string`.
pub(super) const ENCODING: &str = "http://schemas.xmlsoap.org/soap/encoding/";
const INSTANCE: &str = "http://www.w3.org/2001/XMLSchema-instance";
const SOAP_ACTION: &str = "SOAPAction";

/// Versions of SOAP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Version {
    V11,
    V12,
}

impl Version {
    /// The version a binding is for, by the namespace of its details.
    pub(super) fn of_binding(namespace: &str) -> Option<Self> {
        match namespace {
            BINDING_11 => Some(Self::V11),
            BINDING_12 => Some(Self::V12),
            _ => None,
        }
    }

    /// The version of the envelope in `body`.
    pub(crate) fn of_body(body: &Body) -> Option<Self> {
        let Body::Text(text) = body else {
            return None;
        };
        [Self::V11, Self::V12]
            .into_iter()
            .find(|version| text.contains(version.envelope()))
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::V11 => "SOAP 1.1",
            Self::V12 => "SOAP 1.2",
        }
    }

    pub(super) fn binding(self) -> &'static str {
        match self {
            Self::V11 => BINDING_11,
            Self::V12 => BINDING_12,
        }
    }

    fn envelope(self) -> &'static str {
        match self {
            Self::V11 => ENVELOPE_11,
            Self::V12 => ENVELOPE_12,
        }
    }

    fn media_type(self) -> &'static str {
        match self {
            Self::V11 => "text/xml; charset=utf-8",
            Self::V12 => "application/soap+xml; charset=utf-8",
        }
    }

    /// The headers that say what is sent and which operation is meant.
    pub(super) fn request_headers(self, action: &str) -> Vec<HeaderEntry> {
        let entry = |name: &str, value: String| HeaderEntry {
            name: name.to_owned(),
            value,
            enabled: true,
        };
        match self {
            Self::V11 => vec![
                entry(header::CONTENT_TYPE, self.media_type().to_owned()),
                entry(SOAP_ACTION, format!("\"{action}\"")),
            ],
            Self::V12 if action.is_empty() => {
                vec![entry(header::CONTENT_TYPE, self.media_type().to_owned())]
            }
            Self::V12 => vec![entry(
                header::CONTENT_TYPE,
                format!("{}; action=\"{action}\"", self.media_type()),
            )],
        }
    }

    pub(super) fn response_header(self) -> Header {
        Header::new(header::CONTENT_TYPE, self.media_type())
    }

    /// `header` and `body` (indented by two levels) in an envelope;
    /// `namespaces` are those they use, as prefix and address.
    pub(super) fn wrap(
        self,
        header: &str,
        body: &str,
        namespaces: impl Iterator<Item = (String, String)>,
        instance: bool,
    ) -> String {
        let instance = instance.then(|| ("xsi".to_owned(), INSTANCE.to_owned()));
        let mut declared = String::new();
        for (prefix, address) in namespaces.chain(instance) {
            let address = super::escaped(&address);
            // Writing to a string cannot fail.
            let _ = write!(declared, " xmlns:{prefix}=\"{address}\"");
        }
        let part = |name: &str, content: &str| {
            if content.is_empty() {
                format!("  <soap:{name}/>\n")
            } else {
                format!("  <soap:{name}>\n{content}  </soap:{name}>\n")
            }
        };
        format!(
            "<soap:Envelope xmlns:soap=\"{}\"{declared}>\n{}{}</soap:Envelope>\n",
            self.envelope(),
            part("Header", header),
            part("Body", body),
        )
    }
}
