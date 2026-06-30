mod application;
mod data;
mod domain;
mod infrastructure;
mod presentation;
mod server;

use std::env;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context, Result};
use dotenvy::dotenv;
use tracing::info;

use application::auth_service::AuthService;
use application::blog_service::BlogService;
use data::post_repository::PostgresPostRepository;
use data::user_repository::PostgresUserRepository;
use infrastructure::database::{create_pool, run_migrations};
use infrastructure::jwt::JwtService;
use infrastructure::logging::init_tracing;

const DEFAULT_HTTP_ADDR: &str = "0.0.0.0:8080";
const DEFAULT_GRPC_ADDR: &str = "0.0.0.0:50051";

#[actix_web::main]
async fn main() -> Result<()> {
    dotenv().ok();
    init_tracing();

    let database_url = env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let jwt_secret = env::var("JWT_SECRET").context("JWT_SECRET must be set")?;

    let pool = create_pool(&database_url)
        .await
        .context("failed to connect to PostgreSQL")?;
    run_migrations(&pool)
        .await
        .context("failed to apply database migrations")?;

    let jwt_service = Arc::new(JwtService::new(&jwt_secret));
    let user_repository = Arc::new(PostgresUserRepository::new(pool.clone()));
    let post_repository = Arc::new(PostgresPostRepository::new(pool.clone()));
    let auth_service = Arc::new(AuthService::new(user_repository, jwt_service.clone()));
    let blog_service = Arc::new(BlogService::new(post_repository.clone()));

    let http_addr: SocketAddr = env::var("HTTP_ADDR")
        .unwrap_or_else(|_| DEFAULT_HTTP_ADDR.to_string())
        .parse()
        .context("HTTP_ADDR is invalid")?;
    let grpc_addr: SocketAddr = env::var("GRPC_ADDR")
        .unwrap_or_else(|_| DEFAULT_GRPC_ADDR.to_string())
        .parse()
        .context("GRPC_ADDR is invalid")?;

    let http_server = server::build_http_server(
        http_addr,
        auth_service.clone(),
        blog_service.clone(),
        jwt_service.clone(),
    )
    .context("failed to bind HTTP server")?;
    let grpc_server = server::run_grpc_server(grpc_addr, auth_service, blog_service, jwt_service);

    info!(%http_addr, %grpc_addr, "blog server started");

    tokio::select! {
        result = http_server => result.context("HTTP server stopped")?,
        result = grpc_server => result.context("gRPC server stopped")?,
    }

    Ok(())
}
