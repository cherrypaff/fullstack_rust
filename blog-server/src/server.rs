use std::net::SocketAddr;
use std::sync::Arc;

use actix_cors::Cors;
use actix_web::middleware::from_fn;
use actix_web::{web, App, HttpServer};
use tonic::transport::Server;

use crate::application::auth_service::AuthService;
use crate::application::blog_service::BlogService;
use crate::infrastructure::jwt::JwtService;
use crate::presentation::grpc_service::{BlogGrpcService, BlogServiceServer};
use crate::presentation::http_handlers;
use crate::presentation::middleware::jwt_middleware;

pub fn build_http_server(
    addr: SocketAddr,
    auth_service: Arc<AuthService>,
    blog_service: Arc<BlogService>,
    jwt_service: Arc<JwtService>,
) -> std::io::Result<actix_web::dev::Server> {
    let server = HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allowed_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"])
            .allow_any_header()
            .max_age(3600);

        App::new()
            .app_data(web::Data::new(auth_service.clone()))
            .app_data(web::Data::new(blog_service.clone()))
            .app_data(web::Data::new(jwt_service.clone()))
            .wrap(cors)
            .wrap(from_fn(jwt_middleware))
            .service(
                web::scope("/api/auth")
                    .route("/register", web::post().to(http_handlers::register))
                    .route("/login", web::post().to(http_handlers::login)),
            )
            .service(
                web::scope("/api")
                    .route("/posts", web::get().to(http_handlers::list_posts))
                    .route("/posts", web::post().to(http_handlers::create_post))
                    .route("/posts/{id}", web::get().to(http_handlers::get_post))
                    .route("/posts/{id}", web::put().to(http_handlers::update_post))
                    .route("/posts/{id}", web::delete().to(http_handlers::delete_post)),
            )
    })
    .bind(addr)?
    .run();

    Ok(server)
}

pub async fn run_grpc_server(
    addr: SocketAddr,
    auth_service: Arc<AuthService>,
    blog_service: Arc<BlogService>,
    jwt_service: Arc<JwtService>,
) -> Result<(), tonic::transport::Error> {
    let service = BlogGrpcService::new(auth_service, blog_service, jwt_service);

    Server::builder()
        .add_service(BlogServiceServer::new(service))
        .serve(addr)
        .await
}
