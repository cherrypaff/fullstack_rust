use std::sync::Arc;

use actix_web::http::StatusCode;
use actix_web::{web, HttpMessage, HttpRequest, HttpResponse, ResponseError};
use serde::Deserialize;
use serde_json::json;

use crate::application::auth_service::AuthService;
use crate::application::blog_service::BlogService;
use crate::domain::error::BlogError;
use crate::domain::post::{CreatePostRequest, UpdatePostRequest};
use crate::domain::user::{LoginRequest, RegisterRequest};
use crate::presentation::middleware::AuthenticatedUser;

impl ResponseError for BlogError {
    fn status_code(&self) -> StatusCode {
        match self {
            BlogError::UserAlreadyExists => StatusCode::CONFLICT,
            BlogError::InvalidCredentials | BlogError::Unauthorized => StatusCode::UNAUTHORIZED,
            BlogError::UserNotFound | BlogError::PostNotFound => StatusCode::NOT_FOUND,
            BlogError::Forbidden => StatusCode::FORBIDDEN,
            BlogError::InvalidRequest(_) => StatusCode::BAD_REQUEST,
            BlogError::PasswordHash | BlogError::Jwt(_) | BlogError::Database(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(json!({ "error": self.to_string() }))
    }
}

#[derive(Debug, Deserialize)]
pub struct Pagination {
    limit: Option<i64>,
    offset: Option<i64>,
}

pub async fn register(
    auth_service: web::Data<Arc<AuthService>>,
    payload: web::Json<RegisterRequest>,
) -> Result<HttpResponse, BlogError> {
    let response = auth_service.register(payload.into_inner()).await?;
    Ok(HttpResponse::Created().json(response))
}

pub async fn login(
    auth_service: web::Data<Arc<AuthService>>,
    payload: web::Json<LoginRequest>,
) -> Result<HttpResponse, BlogError> {
    let response = auth_service.login(payload.into_inner()).await?;
    Ok(HttpResponse::Ok().json(response))
}

pub async fn create_post(
    req: HttpRequest,
    blog_service: web::Data<Arc<BlogService>>,
    payload: web::Json<CreatePostRequest>,
) -> Result<HttpResponse, BlogError> {
    let user = authenticated_user(&req)?;
    tracing::debug!(user_id = user.user_id, username = %user.username, "creating post");
    let post = blog_service
        .create_post(user.user_id, payload.into_inner())
        .await?;

    Ok(HttpResponse::Created().json(post))
}

pub async fn get_post(
    blog_service: web::Data<Arc<BlogService>>,
    path: web::Path<i64>,
) -> Result<HttpResponse, BlogError> {
    let post = blog_service.get_post(path.into_inner()).await?;
    Ok(HttpResponse::Ok().json(post))
}

pub async fn update_post(
    req: HttpRequest,
    blog_service: web::Data<Arc<BlogService>>,
    path: web::Path<i64>,
    payload: web::Json<UpdatePostRequest>,
) -> Result<HttpResponse, BlogError> {
    let user = authenticated_user(&req)?;
    let post = blog_service
        .update_post(path.into_inner(), user.user_id, payload.into_inner())
        .await?;

    Ok(HttpResponse::Ok().json(post))
}

pub async fn delete_post(
    req: HttpRequest,
    blog_service: web::Data<Arc<BlogService>>,
    path: web::Path<i64>,
) -> Result<HttpResponse, BlogError> {
    let user = authenticated_user(&req)?;
    blog_service
        .delete_post(path.into_inner(), user.user_id)
        .await?;

    Ok(HttpResponse::NoContent().finish())
}

pub async fn list_posts(
    blog_service: web::Data<Arc<BlogService>>,
    query: web::Query<Pagination>,
) -> Result<HttpResponse, BlogError> {
    let response = blog_service.list_posts(query.limit, query.offset).await?;

    Ok(HttpResponse::Ok().json(response))
}

fn authenticated_user(req: &HttpRequest) -> Result<AuthenticatedUser, BlogError> {
    req.extensions()
        .get::<AuthenticatedUser>()
        .cloned()
        .ok_or(BlogError::Unauthorized)
}
