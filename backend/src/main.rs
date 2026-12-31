use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use rmcp::ServiceExt;
use tracing_subscriber::EnvFilter;

use libr3d::privileges::{self, Outcome};
use libr3d::{Config, Library, mcp::Libr3dMcp, server};

/// A self-hosted library for 3D printing projects, with an MCP server.
#[derive(Debug, Parser)]
#[command(name = "libr3d", version, about)]
struct Cli {
    /// Folder holding one sub-folder per project.
    #[arg(long, env = "LIBR3D_LIBRARY", default_value = "./library", global = true)]
    library: PathBuf,

    /// Folder for the index, thumbnails and temporary files
    /// (default: <library>/.libr3d).
    #[arg(long, env = "LIBR3D_DATA_DIR", global = true)]
    data_dir: Option<PathBuf>,

    /// Largest accepted upload, in megabytes.
    #[arg(long, env = "LIBR3D_MAX_UPLOAD_MB", default_value_t = 1024, global = true)]
    max_upload_mb: u64,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the web interface, the REST API and the MCP endpoint (/mcp).
    Serve(ServeArgs),
    /// Index the library folder and exit.
    Scan,
    /// Run the MCP server over stdio, for local AI assistants.
    Mcp,
}

#[derive(Debug, Args)]
struct ServeArgs {
    /// Address to listen on.
    #[arg(long, env = "LIBR3D_BIND", default_value = "127.0.0.1:8080")]
    bind: SocketAddr,

    /// Bearer token required by the MCP endpoint.
    #[arg(long, env = "LIBR3D_MCP_TOKEN", hide_env_values = true)]
    mcp_token: Option<String>,

    /// Host names accepted by the MCP endpoint, comma separated
    /// (loopback only by default, `*` for any).
    #[arg(long, env = "LIBR3D_ALLOWED_HOSTS", value_delimiter = ',')]
    allowed_hosts: Vec<String>,

    /// Do not scan the library on startup.
    #[arg(long, env = "LIBR3D_NO_SCAN")]
    no_scan: bool,
}

fn main() -> anyhow::Result<()> {
    // Logs go to stderr: stdout carries the MCP protocol in stdio mode.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();

    let cli = Cli::parse();
    // Before the runtime starts its threads: every thread must change user.
    match privileges::leave_root(&cli.library)? {
        Outcome::NotRoot => {}
        Outcome::Switched(ids) => {
            tracing::info!(uid = ids.uid, gid = ids.gid, "dropped root privileges");
        }
        Outcome::StaysRoot => tracing::warn!(
            "running as root because the library folder belongs to root; \
             give it to another user or set PUID and PGID"
        ),
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(cli))
}

async fn run(cli: Cli) -> anyhow::Result<()> {
    let config = Config::new(&cli.library, cli.data_dir.clone())
        .with_max_upload_bytes(cli.max_upload_mb.saturating_mul(1024 * 1024));
    let library = Library::open(config).await?;
    tracing::info!(library = %library.config().library_dir.display(), "library opened");

    match cli.command {
        Command::Serve(args) => {
            if !args.no_scan {
                let scanning = library.clone();
                tokio::spawn(async move {
                    if let Err(err) = scanning.scan().await {
                        tracing::error!(error = %err, "initial scan failed");
                    }
                });
            }
            let options = server::ServerOptions {
                mcp_token: args.mcp_token,
                allowed_hosts: args.allowed_hosts,
            };
            server::serve(library, args.bind, options).await
        }
        Command::Scan => {
            let report = library.scan().await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        Command::Mcp => {
            library.scan().await?;
            let service = Libr3dMcp::new(library).serve(rmcp::transport::stdio()).await?;
            service.waiting().await?;
            Ok(())
        }
    }
}
