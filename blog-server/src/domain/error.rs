use thiserror::Error;

#[derive(Debug, Error)]
pub enum BlogError {
    #[error("user not found")]
    #[allow(dead_code)]
    UserNotFound,
    #[error("user already exists")]
    UserAlreadyExists,
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("post not found")]
    PostNotFound,
    #[error("forbidden")]
    Forbidden,
    #[error("unauthorized")]
    Unauthorized,
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("password hashing failed")]
    PasswordHash,
    #[error("jwt error: {0}")]
    Jwt(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}
