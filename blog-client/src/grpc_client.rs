use tonic::metadata::MetadataValue;
use tonic::transport::Channel;
use tonic::Request;

use crate::error::{map_grpc_status, BlogClientError, Result};
use crate::proto;
use crate::proto::blog_service_client::BlogServiceClient;
use crate::{AuthResponse, ListPostsResponse, Post, User};

#[derive(Debug, Clone)]
pub struct GrpcBlogClient {
    inner: BlogServiceClient<Channel>,
}

impl GrpcBlogClient {
    pub async fn connect(endpoint: &str) -> Result<Self> {
        let endpoint = normalize_endpoint(endpoint);
        let inner = BlogServiceClient::connect(endpoint).await?;
        Ok(Self { inner })
    }

    pub async fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse> {
        let response = self
            .inner
            .register(proto::RegisterRequest {
                username: username.to_string(),
                email: email.to_string(),
                password: password.to_string(),
            })
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        auth_from_proto(response)
    }

    pub async fn login(&mut self, username: &str, password: &str) -> Result<AuthResponse> {
        let response = self
            .inner
            .login(proto::LoginRequest {
                username: username.to_string(),
                password: password.to_string(),
            })
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        auth_from_proto(response)
    }

    pub async fn create_post(&mut self, token: &str, title: &str, content: &str) -> Result<Post> {
        let request = with_auth(
            proto::CreatePostRequest {
                title: title.to_string(),
                content: content.to_string(),
            },
            token,
        )?;
        let response = self
            .inner
            .create_post(request)
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        post_response_from_proto(response)
    }

    pub async fn get_post(&mut self, id: i64) -> Result<Post> {
        let response = self
            .inner
            .get_post(proto::GetPostRequest { id })
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        post_response_from_proto(response)
    }

    pub async fn update_post(
        &mut self,
        token: &str,
        id: i64,
        title: Option<&str>,
        content: Option<&str>,
    ) -> Result<Post> {
        let request = with_auth(
            proto::UpdatePostRequest {
                id,
                title: title.unwrap_or_default().to_string(),
                content: content.unwrap_or_default().to_string(),
            },
            token,
        )?;
        let response = self
            .inner
            .update_post(request)
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        post_response_from_proto(response)
    }

    pub async fn delete_post(&mut self, token: &str, id: i64) -> Result<()> {
        let request = with_auth(proto::DeletePostRequest { id }, token)?;
        let response = self
            .inner
            .delete_post(request)
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        if response.success {
            Ok(())
        } else {
            Err(BlogClientError::InvalidResponse(
                "server returned unsuccessful delete response".to_string(),
            ))
        }
    }

    pub async fn list_posts(
        &mut self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<ListPostsResponse> {
        let response = self
            .inner
            .list_posts(proto::ListPostsRequest {
                limit: limit.unwrap_or(10) as i32,
                offset: offset.unwrap_or(0) as i32,
            })
            .await
            .map_err(map_grpc_status)?
            .into_inner();

        Ok(ListPostsResponse {
            posts: response.posts.into_iter().map(post_from_proto).collect(),
            total: response.total,
            limit: response.limit as i64,
            offset: response.offset as i64,
        })
    }
}

fn with_auth<T>(message: T, token: &str) -> Result<Request<T>> {
    let mut request = Request::new(message);
    let value = MetadataValue::try_from(format!("Bearer {token}"))
        .map_err(|_| BlogClientError::InvalidRequest("invalid auth token".to_string()))?;
    request.metadata_mut().insert("authorization", value);
    Ok(request)
}

fn auth_from_proto(response: proto::AuthResponse) -> Result<AuthResponse> {
    let user = response
        .user
        .ok_or_else(|| BlogClientError::InvalidResponse("missing user".to_string()))?;

    Ok(AuthResponse {
        token: response.token,
        user: User {
            id: user.id,
            username: user.username,
            email: user.email,
            created_at: user.created_at,
        },
    })
}

fn post_response_from_proto(response: proto::PostResponse) -> Result<Post> {
    response
        .post
        .map(post_from_proto)
        .ok_or_else(|| BlogClientError::InvalidResponse("missing post".to_string()))
}

fn post_from_proto(post: proto::Post) -> Post {
    Post {
        id: post.id,
        title: post.title,
        content: post.content,
        author_id: post.author_id,
        created_at: post.created_at,
        updated_at: post.updated_at,
    }
}

fn normalize_endpoint(endpoint: &str) -> String {
    if endpoint.starts_with("http://") || endpoint.starts_with("https://") {
        endpoint.to_string()
    } else {
        format!("http://{endpoint}")
    }
}
