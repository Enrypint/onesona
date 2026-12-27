//! The relay as a program. It speaks plain HTTP, so put it behind a reverse proxy that adds TLS.

use std::alloc::System;
use std::env::current_exe;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use std::{fs, io};

use cap::Cap;
use clap::{Parser, Subcommand};
use sona_net::claims::Claims;
use sona_net::server::{Settings, serve};
use sona_net::storage::Storage;
use sona_net::{check, pseudonym};
use tokio::net::TcpListener;

/// Limits what a check may use. See [`check`].
#[global_allocator]
static MEMORY: Cap<System> = Cap::new(System, usize::MAX);

/// Passes avatars between players of Onesona
#[derive(Parser)]
#[command(version)]
struct Options {
    #[command(subcommand)]
    command: Option<Command>,
    /// Folder for everything the relay keeps
    #[arg(long, default_value = "relay", global = true)]
    folder: PathBuf,
    /// File with the secret that hides whose the player ids in the folder are; made the first time [default: <folder>.secret]
    #[arg(long, global = true)]
    secret: Option<PathBuf>,
    /// Address and port to listen on
    #[arg(long, default_value = "127.0.0.1:7660")]
    listen: SocketAddr,
    /// Gigabytes of avatars to keep; those that nobody has worn for longest go first
    #[arg(long, default_value_t = 10)]
    budget: u64,
    /// How many uploaded avatars to check at the same time; each check takes up to 512 MB of memory
    #[arg(long, default_value_t = 1)]
    checks: usize,
    /// Where people can report an avatar, such as an e-mail address
    #[arg(long, default_value = "the person who runs it")]
    contact: String,
}

#[derive(Subcommand)]
enum Command {
    /// Delete an avatar and never take it again
    Block {
        /// The avatar's file, or its hash
        avatar: String,
    },
    /// Give a player id back to whoever comes next
    Release {
        /// The game's name in Sona, such as minecraft
        game: String,
        /// The player's id in that game, such as a Steam id
        player: String,
    },
    /// Tell whether the relay would take an avatar
    Check { file: PathBuf },
}

fn main() -> io::Result<ExitCode> {
    let options = Options::parse();
    // Beside the folder, so that a copy of the folder does not contain it.
    let secret = options.secret.clone().unwrap_or_else(|| options.folder.with_added_extension("secret"));
    match options.command {
        None => run(options, secret)?,
        Some(Command::Block { avatar }) => {
            let hash = fs::read(&avatar).map_or(avatar, |file| blake3::hash(&file).to_string());
            Storage::open(&options.folder, 0)?.block(&hash)?;
        }
        Some(Command::Release { game, player }) => Claims::open(&options.folder, &secret)?.release(&pseudonym(&game, &player))?,
        Some(Command::Check { file }) => {
            MEMORY.set_limit(check::MEMORY).expect("little is in use yet");
            if let Err(reason) = check::check(&file) {
                println!("{reason}");
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[tokio::main]
async fn run(options: Options, secret: PathBuf) -> io::Result<()> {
    let Options { folder, budget, contact, checks, .. } = options;
    let listener = TcpListener::bind(options.listen).await?;
    println!("listening on {}", listener.local_addr()?);
    let (budget, program, tidy_every) = (budget << 30, current_exe()?, Duration::from_secs(60));
    let settings = Settings { folder, secret, budget, contact, program, checks: checks.max(1), tidy_every };
    serve(listener, settings).await
}
