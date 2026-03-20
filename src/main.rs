mod client;
mod kakoune;
mod pi;
mod server;

use clap::{Parser, Subcommand};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};

pub static SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);

extern "C" fn signal_handler(_sig: libc::c_int) {
    SHUTDOWN_REQUESTED.store(true, Ordering::SeqCst);
}

#[derive(Parser)]
#[command(name = "kak-pi", about = "PI agent integration for Kakoune")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print Kakoune RC script to stdout
    Init,
    /// Start the daemon
    Start {
        #[arg(long)]
        session: String,
        #[arg(long)]
        client: String,
        #[arg(long)]
        cwd: String,
    },
    /// Send a message to the daemon
    Send {
        #[arg(long)]
        session: String,
        /// Read message from stdin instead of argument
        #[arg(long)]
        stdin: bool,
        /// Message JSON (when not using --stdin)
        message: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Init => {
            print!("{}", include_str!("../rc/pi.kak"));
        }
        Commands::Start { session, client, cwd } => {
            unsafe {
                let pid = libc::fork();
                if pid < 0 {
                    eprintln!("fork failed");
                    process::exit(1);
                }
                if pid > 0 {
                    // Parent exits
                    process::exit(0);
                }
                libc::setsid();
            }
            // Redirect stdout/stderr to log
            let tmp = std::env::temp_dir();
            let session_dir = tmp.join("kak-pi").join(&session);
            let _ = std::fs::create_dir_all(&session_dir);
            if let Ok(log_file) = std::fs::File::create(session_dir.join("log")) {
                unsafe {
                    let fd = std::os::unix::io::AsRawFd::as_raw_fd(&log_file);
                    libc::dup2(fd, 1);
                    libc::dup2(fd, 2);
                }
            }
            unsafe {
                libc::signal(libc::SIGPIPE, libc::SIG_IGN);
                libc::signal(libc::SIGTERM, signal_handler as *const () as libc::sighandler_t);
                libc::signal(libc::SIGINT, signal_handler as *const () as libc::sighandler_t);
                libc::signal(libc::SIGHUP, signal_handler as *const () as libc::sighandler_t);
            }
            let mut srv = server::Server::new(session, client, cwd);
            if let Err(e) = srv.run() {
                eprintln!("server error: {e}");
                process::exit(1);
            }
        }
        Commands::Send { session, stdin, message } => {
            let msg = if stdin {
                let mut buf = String::new();
                std::io::Read::read_to_string(&mut std::io::stdin(), &mut buf)
                    .expect("failed to read stdin");
                buf
            } else {
                message.expect("message required when not using --stdin")
            };
            let path = client::socket_path(&session);
            if let Err(e) = client::send_message(&path, &msg) {
                eprintln!("failed to send: {e}");
                process::exit(1);
            }
        }
    }
}
