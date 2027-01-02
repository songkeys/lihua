mod args;
mod door;
mod mcp;
mod print;
mod run;
mod server;
mod session;
mod skill;

use std::{
    io::{IsTerminal, Write, stderr},
    process::ExitCode,
};

use args::{Cli, Command, ServerAction, SkillAction};
use clap::Parser;
use run::Reply;
use serde_json::json;
use session::Session;
use tracing_subscriber::{filter::LevelFilter, fmt, prelude::*, registry};

fn main() -> ExitCode {
    let cli = Cli::parse();
    // What goes wrong while nobody waits for the answer.
    let log = fmt::layer().with_writer(stderr).with_ansi(stderr().is_terminal()).with_target(false);
    match &cli.command {
        Command::Server(ServerAction::Run(serving)) => registry().with(log).with(serving.log.clone()).init(),
        _ => registry().with(log.without_time()).with(LevelFilter::WARN).init(),
    }
    let json = cli.json;
    let Reply { text, json: value, done } = match answer(cli) {
        Ok(reply) => reply,
        Err(error) => {
            let _ = writeln!(anstream::stderr(), "{} {error}", print::red("lihua:"));
            return ExitCode::FAILURE;
        }
    };
    let text = if json { format!("{value:#}") } else { text };
    if !text.is_empty() {
        // Whoever reads this may have stopped, as `head` does.
        let _ = writeln!(anstream::stdout(), "{}", text.trim_end());
    }
    if done { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn answer(cli: Cli) -> run::Result {
    let nothing = Reply { text: String::new(), json: json!(null), done: true };
    let wrong = |error: std::io::Error| lihua_core::Error::from(error);
    match cli.command {
        Command::Mcp => mcp::serve(cli.agent, cli.demo).map_err(wrong)?,
        Command::Watch { words, once } => {
            let mut session = Session::open(session::who(cli.agent), cli.demo)?;
            run::watch(&mut session, &words.join(" "), once, cli.json)?;
        }
        Command::Server(ServerAction::Run(serving)) => server::run(serving)?,
        Command::Server(ServerAction::Invite) => return server::invite(),
        Command::Skill { action: None } => return Ok(Reply { text: skill::GUIDE.into(), ..nothing }),
        Command::Skill { action: Some(SkillAction::Install { to }) } => {
            let files = skill::install(to.as_deref()).map_err(wrong)?;
            let lines: Vec<_> = files.iter().map(|file| file.display().to_string()).collect();
            return Ok(Reply { text: lines.join("\n"), json: json!(files), ..nothing });
        }
        Command::SignIn(with) => return door::sign_in(&session::who(cli.agent), with),
        Command::Join { server, code } => return door::join(&server, code.as_deref()),
        Command::Leave { anyway, everything } => return door::leave(&session::who(cli.agent), anyway, everything),
        command => {
            let mut session = Session::open(session::who(cli.agent), cli.demo)?;
            let reply = run::run(&mut session, command);
            if let Some(note) = session.note()? {
                let _ = writeln!(anstream::stderr(), "{}", print::amber(note));
            }
            return reply;
        }
    }
    Ok(nothing)
}
