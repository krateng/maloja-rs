#![forbid(unsafe_code)]

use colored::Colorize;
use log::info;
use maloja_rs::{AppState, PasswordState, server, setup, images_worker};
use std::io;
use std::io::Write;
use tokio::time::{Duration, sleep};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!();

    let mut state = AppState::new(None).await?;

    setup(false, &mut state).await?;

    match state.db.set_initial_password().await? {
        PasswordState::AllGood => {}
        PasswordState::AppGeneratedStillSet => {
            println!(
                "⚠️ {}️",
                "You are still using your auto-generated password.".bright_red().on_bright_white()
            );
            println!(
                "⚠️ {}️",
                "Please change it as soon as possible.".bright_red().on_bright_white()
            );
        }
        PasswordState::NewlyGenerated(new_pw) => {
            println!("Initial password: {}", new_pw.bright_yellow().on_purple());
            println!(
                "⚠️ {}️",
                "Please change your password as soon as possible.".bright_red().on_bright_white()
            );
        }
    }

    // WORKERS
    info!("Starting up async workers...");
    let (handle, queue, cancel) = images_worker::setup(&state);
    state.queue = Some(queue);

    // SERVER
    info!("Starting up server...");
    server::run_server(&state).await?;


    info!("Shutting down...");
    cancel.cancel();
    let _ = handle.await;
    sleep(Duration::from_secs(1)).await;
    io::stdout().flush()?;

    Ok(())
}
