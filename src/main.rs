mod client;
mod kakoune;
mod pi;
mod server;

use clap::{Parser, Subcommand};
use std::process;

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
            eprintln!("start: session={session} client={client} cwd={cwd}");
            // TODO: implement in Task 9
            process::exit(1);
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
