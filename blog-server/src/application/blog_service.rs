use std::sync::Arc;

use crate::data::post_repository::PostgresPostRepository;
use crate::domain::error::BlogError;
use crate::domain::post::{CreatePostRequest, ListPostsResponse, Post, UpdatePostRequest};

const DEFAULT_LIMIT: i64 = 10;
const MAX_LIMIT: i64 = 100;

#[derive(Debug, Clone)]
pub struct BlogService {
    posts: Arc<PostgresPostRepository>,
}

impl BlogService {
    pub fn new(posts: Arc<PostgresPostRepository>) -> Self {
        Self { posts }
    }

    pub async fn create_post(
        &self,
        author_id: i64,
        request: CreatePostRequest,
    ) -> Result<Post, BlogError> {
        validate_post_field("title", &request.title)?;
        validate_post_field("content", &request.content)?;

        self.posts
            .create(request.title.trim(), request.content.trim(), author_id)
            .await
    }

    pub async fn get_post(&self, id: i64) -> Result<Post, BlogError> {
        self.posts
            .find_by_id(id)
            .await?
            .ok_or(BlogError::PostNotFound)
    }

    pub async fn update_post(
        &self,
        post_id: i64,
        author_id: i64,
        request: UpdatePostRequest,
    ) -> Result<Post, BlogError> {
        let current = self.get_post(post_id).await?;
        if current.author_id != author_id {
            return Err(BlogError::Forbidden);
        }

        let title = request
            .title
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&current.title);
        let content = request
            .content
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(&current.content);

        self.posts.update(post_id, title, content).await
    }

    pub async fn delete_post(&self, post_id: i64, author_id: i64) -> Result<(), BlogError> {
        let current = self.get_post(post_id).await?;
        if current.author_id != author_id {
            return Err(BlogError::Forbidden);
        }

        self.posts.delete(post_id).await
    }

    pub async fn list_posts(
        &self,
        limit: Option<i64>,
        offset: Option<i64>,
    ) -> Result<ListPostsResponse, BlogError> {
        let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let offset = offset.unwrap_or(0).max(0);
        let (posts, total) = self.posts.list(limit, offset).await?;

        Ok(ListPostsResponse {
            posts,
            total,
            limit,
            offset,
        })
    }
}

fn validate_post_field(field: &str, value: &str) -> Result<(), BlogError> {
    if value.trim().is_empty() {
        return Err(BlogError::InvalidRequest(format!(
            "{field} must not be empty"
        )));
    }

    Ok(())
}
