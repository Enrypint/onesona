//! The relay as a program. It speaks plain HTTP, so put it behind a reverse proxy that adds TLS.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;
use tokio::net::TcpListener;

/// Connects Sona players and stores the avatars they wear
#[derive(Parser)]
#[command(version)]
struct Options {
    /// Address and port to listen on
    #[arg(long, default_value = "127.0.0.1:7660")]
    listen: SocketAddr,
    /// Where avatar packages are stored
    #[arg(long, default_value = "packages")]
    folder: PathBuf,
    /// Megabytes of packages to keep; the least recently used ones go first
    #[arg(long, default_value_t = 10_000)]
    budget_mb: u64,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let options = Options::parse();
    let listener = TcpListener::bind(options.listen).await?;
    println!("listening on {}", listener.local_addr()?);
    sona_net::server::serve(listener, options.folder, options.budget_mb << 20).await
}
