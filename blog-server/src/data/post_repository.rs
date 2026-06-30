use sqlx::{PgPool, Row};

use crate::domain::error::BlogError;
use crate::domain::post::Post;

#[derive(Debug, Clone)]
pub struct PostgresPostRepository {
    pool: PgPool,
}

impl PostgresPostRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(
        &self,
        title: &str,
        content: &str,
        author_id: i64,
    ) -> Result<Post, BlogError> {
        sqlx::query_as::<_, Post>(
            r#"
            INSERT INTO posts (title, content, author_id)
            VALUES ($1, $2, $3)
            RETURNING id, title, content, author_id, created_at, updated_at
            "#,
        )
        .bind(title)
        .bind(content)
        .bind(author_id)
        .fetch_one(&self.pool)
        .await
        .map_err(BlogError::Database)
    }

    pub async fn find_by_id(&self, id: i64) -> Result<Option<Post>, BlogError> {
        sqlx::query_as::<_, Post>(
            r#"
            SELECT id, title, content, author_id, created_at, updated_at
            FROM posts
            WHERE id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(BlogError::Database)
    }

    pub async fn update(&self, id: i64, title: &str, content: &str) -> Result<Post, BlogError> {
        sqlx::query_as::<_, Post>(
            r#"
            UPDATE posts
            SET title = $1, content = $2, updated_at = NOW()
            WHERE id = $3
            RETURNING id, title, content, author_id, created_at, updated_at
            "#,
        )
        .bind(title)
        .bind(content)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(BlogError::Database)?
        .ok_or(BlogError::PostNotFound)
    }

    pub async fn delete(&self, id: i64) -> Result<(), BlogError> {
        let result = sqlx::query("DELETE FROM posts WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(BlogError::Database)?;

        if result.rows_affected() == 0 {
            return Err(BlogError::PostNotFound);
        }

        Ok(())
    }

    pub async fn list(&self, limit: i64, offset: i64) -> Result<(Vec<Post>, i64), BlogError> {
        let posts = sqlx::query_as::<_, Post>(
            r#"
            SELECT id, title, content, author_id, created_at, updated_at
            FROM posts
            ORDER BY created_at DESC
            LIMIT $1 OFFSET $2
            "#,
        )
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(BlogError::Database)?;

        let total = sqlx::query("SELECT COUNT(*) AS total FROM posts")
            .fetch_one(&self.pool)
            .await
            .map_err(BlogError::Database)?
            .try_get::<i64, _>("total")
            .map_err(BlogError::Database)?;

        Ok((posts, total))
    }
}
