mod client;
mod kakoune;
mod msg;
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
    /// Build a JSON message and print to stdout
    Msg {
        #[command(subcommand)]
        kind: MsgKind,
    },
}

#[derive(Subcommand)]
enum MsgKind {
    /// Prompt message with context
    Prompt {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
        #[arg(long, default_value = "")] file: String,
        #[arg(long, default_value = "")] selection: String,
        #[arg(long, default_value = "0")] line: String,
        #[arg(long, default_value = "0")] col: String,
        #[arg(long, default_value = "")] language: String,
    },
    /// Steer message
    Steer {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
    },
    /// Simple message (abort, shutdown, new-session, etc.)
    Simple {
        #[arg(long = "type")] msg_type: String,
        #[arg(long)] client: String,
    },
    /// Editor state update
    State {
        #[arg(long)] client: String,
        #[arg(long, default_value = "")] file: String,
        #[arg(long, default_value = "")] selection: String,
        #[arg(long, default_value = "0")] line: String,
        #[arg(long, default_value = "0")] col: String,
        #[arg(long, default_value = "")] language: String,
    },
    /// Set model
    SetModel {
        #[arg(long)] client: String,
        #[arg(long)] provider: String,
        #[arg(long)] model_id: String,
    },
    /// UI response with value
    UiResponse {
        #[arg(long)] id: String,
        #[arg(long)] client: String,
        #[arg(long)] value: String,
    },
    /// UI response with confirmation
    UiConfirm {
        #[arg(long)] id: String,
        #[arg(long)] client: String,
        #[arg(long, action = clap::ArgAction::Set)] confirmed: bool,
    },
    /// Follow-up message (queued for after agent finishes)
    FollowUp {
        #[arg(long)] client: String,
        #[arg(long)] message: String,
    },
    /// Set thinking level
    SetThinkingLevel {
        #[arg(long)] client: String,
        #[arg(long)] level: String,
    },
    /// Run bash command via PI
    BashCmd {
        #[arg(long)] client: String,
        #[arg(long)] command: String,
    },
    /// Switch to different session
    SwitchSession {
        #[arg(long)] client: String,
        #[arg(long = "session-path")] session_path: String,
    },
    /// Fork conversation from entry
    ForkMsg {
        #[arg(long)] client: String,
        #[arg(long = "entry-id")] entry_id: String,
    },
    /// Set session display name
    SessionName {
        #[arg(long)] client: String,
        #[arg(long)] name: String,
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
        Commands::Msg { kind } => {
            let json = match kind {
                MsgKind::Prompt { client, message, file, selection, line, col, language } =>
                    msg::prompt(&client, &message, &file, &selection, &line, &col, &language),
                MsgKind::Steer { client, message } =>
                    msg::steer(&client, &message),
                MsgKind::Simple { msg_type, client } =>
                    msg::simple(&msg_type, &client),
                MsgKind::State { client, file, selection, line, col, language } =>
                    msg::state(&client, &file, &selection, &line, &col, &language),
                MsgKind::SetModel { client, provider, model_id } =>
                    msg::set_model(&client, &provider, &model_id),
                MsgKind::UiResponse { id, client, value } =>
                    msg::ui_response(&id, &client, &value),
                MsgKind::UiConfirm { id, client, confirmed } =>
                    msg::ui_response_confirm(&id, &client, confirmed),
                MsgKind::FollowUp { client, message } =>
                    msg::follow_up(&client, &message),
                MsgKind::SetThinkingLevel { client, level } =>
                    msg::set_thinking_level(&client, &level),
                MsgKind::BashCmd { client, command } =>
                    msg::bash_cmd(&client, &command),
                MsgKind::SwitchSession { client, session_path } =>
                    msg::switch_session(&client, &session_path),
                MsgKind::ForkMsg { client, entry_id } =>
                    msg::fork_msg(&client, &entry_id),
                MsgKind::SessionName { client, name } =>
                    msg::set_session_name(&client, &name),
            };
            println!("{json}");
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
