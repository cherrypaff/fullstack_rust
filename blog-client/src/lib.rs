pub mod error;
mod grpc_client;
mod http_client;

use serde::{Deserialize, Serialize};

pub use error::{BlogClientError, Result};

pub mod proto {
    tonic::include_proto!("blog");
}

#[derive(Debug, Clone)]
pub enum Transport {
    Http(String),
    Grpc(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub content: String,
    pub author_id: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListPostsResponse {
    pub posts: Vec<Post>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug)]
pub struct BlogClient {
    transport: Transport,
    http_client: Option<http_client::HttpBlogClient>,
    grpc_client: Option<grpc_client::GrpcBlogClient>,
    token: Option<String>,
}

impl BlogClient {
    pub async fn new(transport: Transport) -> Result<Self> {
        let (http_client, grpc_client) = match &transport {
            Transport::Http(base_url) => (
                Some(http_client::HttpBlogClient::new(base_url)),
                None,
            ),
            Transport::Grpc(endpoint) => (
                None,
                Some(grpc_client::GrpcBlogClient::connect(endpoint).await?),
            ),
        };

        Ok(Self {
            transport,
            http_client,
            grpc_client,
            token: None,
        })
    }

    pub fn set_token(&mut self, token: impl Into<String>) {
        self.token = Some(token.into());
    }

    pub fn get_token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub async fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse> {
        let response = if self.is_http() {
            self.http_client()
                .register(username, email, password)
                .await?
        } else {
            self.grpc_client_mut()
                .register(username, email, password)
                .await?
        };

        self.token = Some(response.token.clone());
        Ok(response)
    }

    pub async fn login(&mut self, username: &str, password: &str) -> Result<AuthResponse> {
        let response = if self.is_http() {
            self.http_client().login(username, password).await?
        } else {
            self.grpc_client_mut().login(username, password).await?
        };

        self.token = Some(response.token.clone());
        Ok(response)
    }

    pub async fn create_post(&mut self, title: &str, content: &str) -> Result<Post> {
        let token = self.require_token()?.to_string();
        if self.is_http() {
            self.http_client().create_post(&token, title, content).await
        } else {
            self.grpc_client_mut()
                .create_post(&token, title, content)
                .await
        }
    }

    pub async fn get_post(&mut self, id: i64) -> Result<Post> {
        if self.is_http() {
            self.http_client().get_post(id).await
        } else {
            self.grpc_client_mut().get_post(id).await
        }
    }

    pub async fn update_post(
        &mut self,
        id: i64,
        title: Option<&str>,
        content: Option<&str>,
    ) -> Result<Post> {
        let token = self.require_token()?.to_string();
        if self.is_http() {
            self.http_client()
                .update_post(&token, id, title, content)
                .await
        } else {
            self.grpc_client_mut()
                .update_post(&token, id, title, content)
                .await
        }
    }

    pub async fn delete_post(&mut self, id: i64) -> Result<()> {
        let token = self.require_token()?.to_string();
        if self.is_http() {
            self.http_client().delete_post(&token, id).await
        } else {
            self.grpc_client_mut().delete_post(&token, id).await
        }
    }

    pub async fn list_posts(
        &mut self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<ListPostsResponse> {
        if self.is_http() {
            self.http_client().list_posts(limit, offset).await
        } else {
            self.grpc_client_mut().list_posts(limit, offset).await
        }
    }

    fn is_http(&self) -> bool {
        matches!(&self.transport, Transport::Http(_))
    }

    fn require_token(&self) -> Result<&str> {
        self.token.as_deref().ok_or(BlogClientError::MissingToken)
    }

    fn http_client(&self) -> &http_client::HttpBlogClient {
        self.http_client
            .as_ref()
            .expect("HTTP client must exist for HTTP transport")
    }

    fn grpc_client_mut(&mut self) -> &mut grpc_client::GrpcBlogClient {
        self.grpc_client
            .as_mut()
            .expect("gRPC client must exist for gRPC transport")
    }
}
