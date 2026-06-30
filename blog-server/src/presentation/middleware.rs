use std::sync::Arc;

use actix_web::body::MessageBody;
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::error::{ErrorInternalServerError, ErrorUnauthorized};
use actix_web::http::header::AUTHORIZATION;
use actix_web::middleware::Next;
use actix_web::{web, Error, HttpMessage};

use crate::infrastructure::jwt::JwtService;

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: i64,
    pub username: String,
}

pub async fn jwt_middleware(
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, Error> {
    if !is_protected_route(&req) {
        return next.call(req).await;
    }

    let jwt_service = req
        .app_data::<web::Data<Arc<JwtService>>>()
        .cloned()
        .ok_or_else(|| ErrorInternalServerError("JWT service is not configured"))?;
    let token = bearer_token(&req).ok_or_else(|| ErrorUnauthorized("missing bearer token"))?;
    let claims = jwt_service
        .verify_token(token)
        .map_err(|_| ErrorUnauthorized("invalid bearer token"))?;

    req.extensions_mut().insert(AuthenticatedUser {
        user_id: claims.user_id,
        username: claims.username,
    });

    next.call(req).await
}

fn is_protected_route(req: &ServiceRequest) -> bool {
    let method = req.method().as_str();
    let path = req.path();

    (method == "POST" && path == "/api/posts")
        || ((method == "PUT" || method == "DELETE") && path.starts_with("/api/posts/"))
}

fn bearer_token(req: &ServiceRequest) -> Option<&str> {
    let authorization = req.headers().get(AUTHORIZATION)?.to_str().ok()?;
    authorization
        .strip_prefix("Bearer ")
        .or_else(|| authorization.strip_prefix("bearer "))
}
