use std::sync::Arc;

use tonic::{Request, Response, Status};

use crate::application::auth_service::AuthService;
use crate::application::blog_service::BlogService as ApplicationBlogService;
use crate::domain::error::BlogError;
use crate::domain::post::{CreatePostRequest, Post, UpdatePostRequest};
use crate::domain::user::{LoginRequest, PublicUser, RegisterRequest};
use crate::infrastructure::jwt::{Claims, JwtService};

pub mod proto {
    tonic::include_proto!("blog");
}

pub use proto::blog_service_server::BlogServiceServer;

#[derive(Clone)]
pub struct BlogGrpcService {
    auth_service: Arc<AuthService>,
    blog_service: Arc<ApplicationBlogService>,
    jwt_service: Arc<JwtService>,
}

impl BlogGrpcService {
    pub fn new(
        auth_service: Arc<AuthService>,
        blog_service: Arc<ApplicationBlogService>,
        jwt_service: Arc<JwtService>,
    ) -> Self {
        Self {
            auth_service,
            blog_service,
            jwt_service,
        }
    }

    fn claims_from_metadata<T>(&self, request: &Request<T>) -> Result<Claims, Status> {
        let authorization = request
            .metadata()
            .get("authorization")
            .ok_or_else(|| Status::unauthenticated("missing authorization metadata"))?
            .to_str()
            .map_err(|_| Status::unauthenticated("invalid authorization metadata"))?;

        let token = authorization
            .strip_prefix("Bearer ")
            .or_else(|| authorization.strip_prefix("bearer "))
            .ok_or_else(|| Status::unauthenticated("expected Bearer token"))?;

        self.jwt_service
            .verify_token(token)
            .map_err(error_to_status)
    }
}

#[tonic::async_trait]
impl proto::blog_service_server::BlogService for BlogGrpcService {
    async fn register(
        &self,
        request: Request<proto::RegisterRequest>,
    ) -> Result<Response<proto::AuthResponse>, Status> {
        let request = request.into_inner();
        let response = self
            .auth_service
            .register(RegisterRequest {
                username: request.username,
                email: request.email,
                password: request.password,
            })
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(to_proto_auth_response(
            response.token,
            response.user,
        )))
    }

    async fn login(
        &self,
        request: Request<proto::LoginRequest>,
    ) -> Result<Response<proto::AuthResponse>, Status> {
        let request = request.into_inner();
        let response = self
            .auth_service
            .login(LoginRequest {
                username: request.username,
                password: request.password,
            })
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(to_proto_auth_response(
            response.token,
            response.user,
        )))
    }

    async fn create_post(
        &self,
        request: Request<proto::CreatePostRequest>,
    ) -> Result<Response<proto::PostResponse>, Status> {
        let claims = self.claims_from_metadata(&request)?;
        let request = request.into_inner();
        let post = self
            .blog_service
            .create_post(
                claims.user_id,
                CreatePostRequest {
                    title: request.title,
                    content: request.content,
                },
            )
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(proto::PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn get_post(
        &self,
        request: Request<proto::GetPostRequest>,
    ) -> Result<Response<proto::PostResponse>, Status> {
        let post = self
            .blog_service
            .get_post(request.into_inner().id)
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(proto::PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn update_post(
        &self,
        request: Request<proto::UpdatePostRequest>,
    ) -> Result<Response<proto::PostResponse>, Status> {
        let claims = self.claims_from_metadata(&request)?;
        let request = request.into_inner();
        let post = self
            .blog_service
            .update_post(
                request.id,
                claims.user_id,
                UpdatePostRequest {
                    title: non_empty(request.title),
                    content: non_empty(request.content),
                },
            )
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(proto::PostResponse {
            post: Some(to_proto_post(post)),
        }))
    }

    async fn delete_post(
        &self,
        request: Request<proto::DeletePostRequest>,
    ) -> Result<Response<proto::DeletePostResponse>, Status> {
        let claims = self.claims_from_metadata(&request)?;
        self.blog_service
            .delete_post(request.into_inner().id, claims.user_id)
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(proto::DeletePostResponse { success: true }))
    }

    async fn list_posts(
        &self,
        request: Request<proto::ListPostsRequest>,
    ) -> Result<Response<proto::ListPostsResponse>, Status> {
        let request = request.into_inner();
        let response = self
            .blog_service
            .list_posts(Some(request.limit as i64), Some(request.offset as i64))
            .await
            .map_err(error_to_status)?;

        Ok(Response::new(proto::ListPostsResponse {
            posts: response.posts.into_iter().map(to_proto_post).collect(),
            total: response.total,
            limit: response.limit as i32,
            offset: response.offset as i32,
        }))
    }
}

fn non_empty(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

fn to_proto_auth_response(token: String, user: PublicUser) -> proto::AuthResponse {
    proto::AuthResponse {
        token,
        user: Some(proto::User {
            id: user.id,
            username: user.username,
            email: user.email,
            created_at: user.created_at.to_rfc3339(),
        }),
    }
}

fn to_proto_post(post: Post) -> proto::Post {
    proto::Post {
        id: post.id,
        title: post.title,
        content: post.content,
        author_id: post.author_id,
        created_at: post.created_at.to_rfc3339(),
        updated_at: post.updated_at.to_rfc3339(),
    }
}

fn error_to_status(error: BlogError) -> Status {
    match error {
        BlogError::UserAlreadyExists => Status::already_exists("user already exists"),
        BlogError::InvalidCredentials | BlogError::Unauthorized => {
            Status::unauthenticated(error.to_string())
        }
        BlogError::UserNotFound | BlogError::PostNotFound => Status::not_found(error.to_string()),
        BlogError::Forbidden => Status::permission_denied("forbidden"),
        BlogError::InvalidRequest(message) => Status::invalid_argument(message),
        BlogError::PasswordHash | BlogError::Jwt(_) | BlogError::Database(_) => {
            Status::internal(error.to_string())
        }
    }
}
