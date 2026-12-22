use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    path::PathBuf,
    process::ExitCode,
};

use clap::Parser;
use restaurant_ops_server::{
    api::{AppState, now, router},
    db::Db,
    models::Chaos,
};

/// Local backend for the Restaurant Ops app of the Riverpod course.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Port to listen on
    #[arg(long, default_value_t = 8080)]
    port: u16,
    /// Also accept real phones on the same Wi-Fi, not only this computer
    #[arg(long)]
    lan: bool,
    /// Database file [default: restaurant.db next to this program]
    #[arg(long)]
    db: Option<PathBuf>,
    /// Delete the database and start a fresh evening
    #[arg(long)]
    reset: bool,
    /// Make every request wait this many milliseconds
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u64).range(0..=30_000))]
    delay: u64,
    /// Make this percentage of requests fail
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u64).range(0..=100))]
    fail: u64,
    /// Manager PIN
    #[arg(long, default_value = "123456")]
    pin: String,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Args::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("\n  {message}\n");
            // A double-clicked .exe closes its window at once, before anyone can read why.
            #[cfg(windows)]
            {
                eprintln!("  Press Enter to close.");
                let _ = std::io::stdin().read_line(&mut String::new());
            }
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), String> {
    let ip = if args.lan { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    // Take the port first: a second copy must not touch the database of the first one.
    let listener = tokio::net::TcpListener::bind(SocketAddr::from((ip, args.port))).await.map_err(|error| {
        if error.kind() == std::io::ErrorKind::AddrInUse {
            format!(
                "Port {0} is busy. The server may already be running. If not, try --port {1}",
                args.port,
                args.port.saturating_add(1)
            )
        } else {
            format!("Can't listen on port {}: {error}", args.port)
        }
    })?;

    let path = match args.db {
        Some(path) => path,
        None => std::env::current_exe().map_err(|error| error.to_string())?.with_file_name("restaurant.db"),
    };
    if args.reset && path.exists() {
        if !Db::is_ours(&path) {
            return Err(format!("{} isn't a Restaurant Ops database, so --reset won't delete it.", path.display()));
        }
        std::fs::remove_file(&path).map_err(|error| format!("Can't delete {}: {error}", path.display()))?;
    }
    let (db, is_new) = Db::open(&path, now())
        .map_err(|error| format!("Can't open {}: {error}\n  Choose another place with --db", path.display()))?;
    let hours_old = (now() - db.seeded_at().map_err(|error| error.to_string())?) / 3_600_000;

    let port = listener.local_addr().map_err(|error| error.to_string())?.port();
    println!("\n  Bait El Fool · Restaurant Ops server {}\n", env!("CARGO_PKG_VERSION"));
    println!("  This computer     http://localhost:{port}");
    println!("  Android emulator  http://10.0.2.2:{port}");
    match lan_ip() {
        Some(ip) if args.lan => println!("  Phones on Wi-Fi   http://{ip}:{port}"),
        _ if args.lan => println!("  Phones on Wi-Fi   this computer isn't on a network"),
        _ => println!("  Phones on Wi-Fi   off, start with --lan"),
    }
    println!("  Database          {}{}", path.display(), if is_new { " (new)" } else { "" });
    if args.delay > 0 || args.fail > 0 {
        println!("  On purpose        {} ms late, {}% of requests fail", args.delay, args.fail);
    }
    if hours_old >= 12 {
        println!("\n  This evening started {hours_old} hours ago. For a fresh one: --reset");
    }
    println!("\n  Ctrl+C stops the server.\n");

    let app = AppState::new(db, args.pin, Chaos { delay_ms: args.delay, fail_percent: args.fail }, true);
    tokio::select! {
        result = axum::serve(listener, router(app)) => result.map_err(|error| error.to_string()),
        _ = tokio::signal::ctrl_c() => { println!("\n  Stopped. The data is saved."); Ok(()) }
    }
}

/// The address other devices use for this computer. "Connecting" a UDP socket only asks the
/// system which network it would use; nothing is sent.
fn lan_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 80)).ok()?;
    socket.local_addr().ok().map(|address| address.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}
