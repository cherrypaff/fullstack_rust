use std::sync::Arc;

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;

use crate::data::user_repository::PostgresUserRepository;
use crate::domain::error::BlogError;
use crate::domain::user::{AuthResponse, LoginRequest, PublicUser, RegisterRequest};
use crate::infrastructure::jwt::JwtService;

#[derive(Clone)]
pub struct AuthService {
    users: Arc<PostgresUserRepository>,
    jwt: Arc<JwtService>,
}

impl AuthService {
    pub fn new(users: Arc<PostgresUserRepository>, jwt: Arc<JwtService>) -> Self {
        Self { users, jwt }
    }

    pub async fn register(&self, request: RegisterRequest) -> Result<AuthResponse, BlogError> {
        validate_auth_field("username", &request.username)?;
        validate_auth_field("email", &request.email)?;
        validate_auth_field("password", &request.password)?;

        let password_hash = hash_password(&request.password)?;
        let user = self
            .users
            .create(&request.username, &request.email, &password_hash)
            .await?;
        let token = self.jwt.generate_token(user.id, &user.username)?;

        Ok(AuthResponse {
            token,
            user: PublicUser::from(user),
        })
    }

    pub async fn login(&self, request: LoginRequest) -> Result<AuthResponse, BlogError> {
        validate_auth_field("username", &request.username)?;
        validate_auth_field("password", &request.password)?;

        let user = self
            .users
            .find_by_username(&request.username)
            .await?
            .ok_or(BlogError::InvalidCredentials)?;

        verify_password(&request.password, &user.password_hash)?;
        let token = self.jwt.generate_token(user.id, &user.username)?;

        Ok(AuthResponse {
            token,
            user: PublicUser::from(user),
        })
    }
}

fn validate_auth_field(field: &str, value: &str) -> Result<(), BlogError> {
    if value.trim().is_empty() {
        return Err(BlogError::InvalidRequest(format!(
            "{field} must not be empty"
        )));
    }

    Ok(())
}

fn hash_password(password: &str) -> Result<String, BlogError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| BlogError::PasswordHash)
}

fn verify_password(password: &str, password_hash: &str) -> Result<(), BlogError> {
    let parsed_hash =
        PasswordHash::new(password_hash).map_err(|_| BlogError::InvalidCredentials)?;
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .map_err(|_| BlogError::InvalidCredentials)
}
