mod args;
mod mcp;
mod print;
mod run;
mod session;
mod skill;

use std::{io::Write, process::ExitCode};

use args::{Cli, Command, SkillAction};
use clap::Parser;
use run::Reply;
use serde_json::json;
use session::Session;

fn main() -> ExitCode {
    // What goes wrong while nobody waits for the answer.
    let warnings = tracing_subscriber::fmt().with_max_level(tracing::Level::WARN).with_writer(std::io::stderr);
    warnings.without_time().with_target(false).init();
    let cli = Cli::parse();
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
        Command::Watch => run::watch(&Session::open(session::who(cli.agent), cli.demo)?, cli.json)?,
        Command::Skill { action: None } => return Ok(Reply { text: skill::SKILL.into(), ..nothing }),
        Command::Skill { action: Some(SkillAction::Install { to }) } => {
            let files = skill::install(to.as_deref()).map_err(wrong)?;
            let lines: Vec<_> = files.iter().map(|file| file.display().to_string()).collect();
            return Ok(Reply { text: lines.join("\n"), json: json!(files), ..nothing });
        }
        command => return run::run(&mut Session::open(session::who(cli.agent), cli.demo)?, command),
    }
    Ok(nothing)
}
