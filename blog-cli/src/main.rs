use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use blog_client::{BlogClient, Transport};
use clap::{Parser, Subcommand};

const TOKEN_FILE: &str = ".blog_token";
const DEFAULT_HTTP_SERVER: &str = "http://127.0.0.1:8080";
const DEFAULT_GRPC_SERVER: &str = "http://127.0.0.1:50051";

#[derive(Debug, Parser)]
#[command(name = "blog-cli", about = "HTTP/gRPC client for the blog project")]
struct Cli {
    #[arg(long, global = true, help = "Use gRPC instead of HTTP")]
    grpc: bool,
    #[arg(
        long,
        global = true,
        help = "Server URL, for example http://localhost:8080"
    )]
    server: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Register {
        #[arg(long)]
        username: String,
        #[arg(long)]
        email: String,
        #[arg(long)]
        password: String,
    },
    Login {
        #[arg(long)]
        username: String,
        #[arg(long)]
        password: String,
    },
    Create {
        #[arg(long)]
        title: String,
        #[arg(long)]
        content: String,
    },
    Get {
        #[arg(long)]
        id: i64,
    },
    Update {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        content: Option<String>,
    },
    Delete {
        #[arg(long)]
        id: i64,
    },
    List {
        #[arg(long, default_value_t = 10)]
        limit: i64,
        #[arg(long, default_value_t = 0)]
        offset: i64,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();
    let transport = if cli.grpc {
        Transport::Grpc(
            cli.server
                .unwrap_or_else(|| DEFAULT_GRPC_SERVER.to_string()),
        )
    } else {
        Transport::Http(normalize_http_server(
            cli.server
                .unwrap_or_else(|| DEFAULT_HTTP_SERVER.to_string()),
        ))
    };

    let mut client = BlogClient::new(transport).await?;
    if let Some(token) = load_token()? {
        client.set_token(token);
    }

    match cli.command {
        Commands::Register {
            username,
            email,
            password,
        } => {
            let response = client.register(&username, &email, &password).await?;
            save_current_token(&client)?;
            print_json(&response)?;
        }
        Commands::Login { username, password } => {
            let response = client.login(&username, &password).await?;
            save_current_token(&client)?;
            print_json(&response)?;
        }
        Commands::Create { title, content } => {
            let post = client.create_post(&title, &content).await?;
            print_json(&post)?;
        }
        Commands::Get { id } => {
            let post = client.get_post(id).await?;
            print_json(&post)?;
        }
        Commands::Update { id, title, content } => {
            if title.is_none() && content.is_none() {
                anyhow::bail!("provide --title, --content, or both");
            }

            let post = client
                .update_post(id, title.as_deref(), content.as_deref())
                .await?;
            print_json(&post)?;
        }
        Commands::Delete { id } => {
            client.delete_post(id).await?;
            println!("post {id} deleted");
        }
        Commands::List { limit, offset } => {
            let posts = client.list_posts(Some(limit), Some(offset)).await?;
            print_json(&posts)?;
        }
    }

    Ok(())
}

fn load_token() -> Result<Option<String>> {
    if !Path::new(TOKEN_FILE).exists() {
        return Ok(None);
    }

    let token = fs::read_to_string(TOKEN_FILE)
        .with_context(|| format!("failed to read {TOKEN_FILE}"))?
        .trim()
        .to_string();

    Ok((!token.is_empty()).then_some(token))
}

fn save_current_token(client: &BlogClient) -> Result<()> {
    if let Some(token) = client.get_token() {
        fs::write(TOKEN_FILE, token).with_context(|| format!("failed to write {TOKEN_FILE}"))?;
    }

    Ok(())
}

fn normalize_http_server(server: String) -> String {
    if server.starts_with("http://") || server.starts_with("https://") {
        server
    } else {
        format!("http://{server}")
    }
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
