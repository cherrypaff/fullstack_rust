use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{map_http_status, Result};
use crate::{AuthResponse, ListPostsResponse, Post};

#[derive(Debug, Clone)]
pub struct HttpBlogClient {
    base_url: String,
    client: reqwest::Client,
}

#[derive(Debug, Serialize)]
struct RegisterBody<'a> {
    username: &'a str,
    email: &'a str,
    password: &'a str,
}

#[derive(Debug, Serialize)]
struct LoginBody<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Debug, Serialize)]
struct CreatePostBody<'a> {
    title: &'a str,
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct UpdatePostBody<'a> {
    title: Option<&'a str>,
    content: Option<&'a str>,
}

impl HttpBlogClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: trim_trailing_slash(base_url.into()),
            client: reqwest::Client::new(),
        }
    }

    pub async fn register(
        &self,
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse> {
        let response = self
            .client
            .post(self.url("/api/auth/register"))
            .json(&RegisterBody {
                username,
                email,
                password,
            })
            .send()
            .await?;

        parse_json(response).await
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<AuthResponse> {
        let response = self
            .client
            .post(self.url("/api/auth/login"))
            .json(&LoginBody { username, password })
            .send()
            .await?;

        parse_json(response).await
    }

    pub async fn create_post(&self, token: &str, title: &str, content: &str) -> Result<Post> {
        let response = self
            .client
            .post(self.url("/api/posts"))
            .bearer_auth(token)
            .json(&CreatePostBody { title, content })
            .send()
            .await?;

        parse_json(response).await
    }

    pub async fn get_post(&self, id: i64) -> Result<Post> {
        let response = self
            .client
            .get(self.url(&format!("/api/posts/{id}")))
            .send()
            .await?;

        parse_json(response).await
    }

    pub async fn update_post(
        &self,
        token: &str,
        id: i64,
        title: Option<&str>,
        content: Option<&str>,
    ) -> Result<Post> {
        let response = self
            .client
            .put(self.url(&format!("/api/posts/{id}")))
            .bearer_auth(token)
            .json(&UpdatePostBody { title, content })
            .send()
            .await?;

        parse_json(response).await
    }

    pub async fn delete_post(&self, token: &str, id: i64) -> Result<()> {
        let response = self
            .client
            .delete(self.url(&format!("/api/posts/{id}")))
            .bearer_auth(token)
            .send()
            .await?;

        parse_empty(response).await
    }

    pub async fn list_posts(
        &self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<ListPostsResponse> {
        let mut request = self.client.get(self.url("/api/posts"));
        if let Some(limit) = limit {
            request = request.query(&[("limit", limit)]);
        }
        if let Some(offset) = offset {
            request = request.query(&[("offset", offset)]);
        }

        parse_json(request.send().await?).await
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

async fn parse_json<T>(response: reqwest::Response) -> Result<T>
where
    T: DeserializeOwned,
{
    let status = response.status();
    if status.is_success() {
        return Ok(response.json::<T>().await?);
    }

    let body = response.text().await.unwrap_or_default();
    Err(map_http_status(status, body))
}

async fn parse_empty(response: reqwest::Response) -> Result<()> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }

    let body = response.text().await.unwrap_or_default();
    Err(map_http_status(status, body))
}

fn trim_trailing_slash(value: String) -> String {
    value.trim_end_matches('/').to_string()
}
