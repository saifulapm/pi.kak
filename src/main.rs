mod pi;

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
        Commands::Send { session, stdin, message: _ } => {
            eprintln!("send: session={session} stdin={stdin}");
            // TODO: implement in Task 6
            process::exit(1);
        }
    }
}
