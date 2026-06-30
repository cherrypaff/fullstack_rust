use thiserror::Error;
use tonic::Code;

#[derive(Debug, Error)]
pub enum BlogClientError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("gRPC transport failed: {0}")]
    GrpcTransport(#[from] tonic::transport::Error),
    #[error("gRPC request failed: {0}")]
    GrpcStatus(#[from] tonic::Status),
    #[error("missing auth token; run login or register first")]
    MissingToken,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("server error: {0}")]
    Server(String),
    #[error("invalid response: {0}")]
    InvalidResponse(String),
}

pub type Result<T> = std::result::Result<T, BlogClientError>;

pub fn map_http_status(status: reqwest::StatusCode, body: String) -> BlogClientError {
    let message = if body.trim().is_empty() {
        status.to_string()
    } else {
        body
    };

    match status.as_u16() {
        400 => BlogClientError::InvalidRequest(message),
        401 => BlogClientError::Unauthorized(message),
        403 => BlogClientError::Unauthorized(message),
        404 => BlogClientError::NotFound(message),
        409 => BlogClientError::InvalidRequest(message),
        _ => BlogClientError::Server(message),
    }
}

pub fn map_grpc_status(status: tonic::Status) -> BlogClientError {
    match status.code() {
        Code::Unauthenticated | Code::PermissionDenied => {
            BlogClientError::Unauthorized(status.message().to_string())
        }
        Code::NotFound => BlogClientError::NotFound(status.message().to_string()),
        Code::InvalidArgument | Code::AlreadyExists => {
            BlogClientError::InvalidRequest(status.message().to_string())
        }
        _ => BlogClientError::GrpcStatus(status),
    }
}
