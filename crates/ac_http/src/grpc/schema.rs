//! The schema of a method: from the collection's `.proto` files if they
//! describe it, else asked from the server (gRPC server reflection).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ac_app::TransportError;
use prost::Message;
use prost_reflect::prost_types::FileDescriptorProto;
use prost_reflect::{DescriptorPool, MethodDescriptor};

use super::Target;
use super::status;
use super::wire::Channel;

/// Services that answer questions about the schema, newest first; the
/// messages of both are the same.
const REFLECTION: [&str; 2] = [
    "grpc.reflection.v1.ServerReflection",
    "grpc.reflection.v1alpha.ServerReflection",
];
const REFLECTION_METHOD: &str = "ServerReflectionInfo";
const PROTO_EXTENSION: &str = "proto";

/// Finds the called method.
pub(super) async fn find(
    channel: &Channel<'_>,
    target: &Target,
    protos: Option<&Path>,
) -> Result<MethodDescriptor, TransportError> {
    if let Some(dir) = protos {
        let dir = dir.to_owned();
        let pool = tokio::task::spawn_blocking(move || compile(&dir))
            .await
            .map_err(|error| TransportError::Other(error.to_string()))??;
        // Files for other servers do not matter.
        if pool.get_service_by_name(&target.service).is_some() {
            return method(&pool, target);
        }
    }
    method(&reflect(channel, target).await?, target)
}

fn method(pool: &DescriptorPool, target: &Target) -> Result<MethodDescriptor, TransportError> {
    let Target {
        service, method, ..
    } = target;
    pool.get_service_by_name(service)
        .ok_or_else(|| missing(format!("There is no service {service}.")))?
        .methods()
        .find(|candidate| candidate.name() == method)
        .ok_or_else(|| missing(format!("{service} has no method {method}.")))
}

fn missing(detail: String) -> TransportError {
    TransportError::GrpcSchema(detail)
}

/// All `.proto` files below `dir`; imports are relative to it. A missing
/// folder is an empty schema.
fn compile(dir: &Path) -> Result<DescriptorPool, TransportError> {
    let mut files = Vec::new();
    if dir.is_dir() {
        collect(dir, &mut files).map_err(|error| TransportError::File {
            path: dir.display().to_string(),
            detail: error.to_string(),
        })?;
    }
    if files.is_empty() {
        return Ok(DescriptorPool::new());
    }
    files.sort();
    let invalid = |error: protox::Error| {
        let file = error.file().map(|file| format!("{file}: "));
        missing(format!("{}{error}", file.unwrap_or_default()))
    };
    let mut compiler = protox::Compiler::new([dir]).map_err(invalid)?;
    compiler.include_imports(true);
    compiler.open_files(files).map_err(invalid)?;
    Ok(compiler.descriptor_pool())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == PROTO_EXTENSION) {
            files.push(path);
        }
    }
    Ok(())
}

/// Asks the server for the files that describe the service.
async fn reflect(channel: &Channel<'_>, target: &Target) -> Result<DescriptorPool, TransportError> {
    let mut last = String::new();
    for reflection in REFLECTION {
        let symbol = Question::Symbol(target.service.clone());
        let mut files = match ask(channel, reflection, symbol).await? {
            Ok(files) => files,
            Err(NoAnswer::NoReflection) => continue,
            Err(NoAnswer::Refused(detail)) => {
                last = detail;
                break;
            }
        };
        // Servers may leave out what the files import.
        let mut asked = BTreeSet::new();
        while let Some(name) = missing_import(&files, &asked) {
            asked.insert(name.clone());
            if let Ok(more) = ask(channel, reflection, Question::File(name)).await? {
                files.extend(more);
            }
        }
        let mut known = BTreeSet::new();
        files.retain(|file| known.insert(file.name().to_owned()));
        // Knows Google's common types, which servers may leave out, too.
        let mut pool = DescriptorPool::global();
        files.retain(|file| pool.get_file_by_name(file.name()).is_none());
        pool.add_file_descriptor_protos(files)
            .map_err(|error| missing(error.to_string()))?;
        return Ok(pool);
    }
    Err(missing(last))
}

/// An imported file that is neither there nor was asked for.
fn missing_import(files: &[FileDescriptorProto], asked: &BTreeSet<String>) -> Option<String> {
    files
        .iter()
        .flat_map(|file| &file.dependency)
        .find(|import| !asked.contains(*import) && !files.iter().any(|f| f.name() == *import))
        .cloned()
}

/// Why reflection gave no files.
enum NoAnswer {
    /// The server does not offer (this version of) it.
    NoReflection,
    /// It does not know what was asked for, or did not want to say.
    Refused(String),
}

async fn ask(
    channel: &Channel<'_>,
    reflection: &str,
    question: Question,
) -> Result<Result<Vec<FileDescriptorProto>, NoAnswer>, TransportError> {
    let request = ReflectionRequest {
        question: Some(question),
    };
    let reply = channel
        .call(reflection, REFLECTION_METHOD, &[request.encode_to_vec()])
        .await?;
    if reply.is_unimplemented() {
        return Ok(Err(NoAnswer::NoReflection));
    }
    let Some(message) = reply.messages.first() else {
        let detail = format!("{}: {}", status::name(reply.status), reply.message);
        return Ok(Err(NoAnswer::Refused(detail)));
    };
    let invalid = |error: prost::DecodeError| missing(error.to_string());
    let response = ReflectionResponse::decode(message.as_slice()).map_err(invalid)?;
    if let Some(files) = response.files {
        return files
            .files
            .iter()
            .map(|bytes| FileDescriptorProto::decode(bytes.as_slice()).map_err(invalid))
            .collect::<Result<_, _>>()
            .map(Ok);
    }
    let detail = response.error.map_or_default(|error| error.message);
    Ok(Err(NoAnswer::Refused(detail)))
}

// The parts of `grpc/reflection/v1/reflection.proto` used here.

#[derive(Clone, PartialEq, prost::Message)]
pub(super) struct ReflectionRequest {
    #[prost(oneof = "Question", tags = "3, 4")]
    pub question: Option<Question>,
}

#[derive(Clone, PartialEq, prost::Oneof)]
pub(super) enum Question {
    #[prost(string, tag = "3")]
    File(String),
    #[prost(string, tag = "4")]
    Symbol(String),
}

#[derive(Clone, PartialEq, prost::Message)]
pub(super) struct ReflectionResponse {
    #[prost(message, optional, tag = "4")]
    pub files: Option<Files>,
    #[prost(message, optional, tag = "7")]
    pub error: Option<ReflectionError>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub(super) struct Files {
    #[prost(bytes = "vec", repeated, tag = "1")]
    pub files: Vec<Vec<u8>>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub(super) struct ReflectionError {
    #[prost(string, tag = "2")]
    pub message: String,
}
