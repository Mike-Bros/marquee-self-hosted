// Local console commands for the server host.
//
// This is the only path that may change an owner or a role. It runs before the
// axum server starts, opens the SQLite file directly and is never mounted on
// the router, so no web request can reach it.

use std::path::Path;
use std::process::ExitCode;

use crate::db::scoped;
use crate::db::Db;
use crate::server::config;

const USAGE: &str =
    "usage: marquee-self-hosted console set-role --subject <subject> --role <owner|member>";

/// Run the console command when the first argument is `console`.
pub fn run_if_requested(args: &[String]) -> Option<ExitCode> {
    if args.first().map(String::as_str) != Some("console") {
        return None;
    }
    Some(run(&args[1..]))
}

fn run(args: &[String]) -> ExitCode {
    match parse(args) {
        Ok((subject, role)) => {
            let database_path = config::data_dir_from_env().join("marquee.db");
            match set_role(&database_path, &subject, &role) {
                Ok(message) => {
                    println!("{message}");
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("console error: {message}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(message) => {
            eprintln!("{message}");
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Result<(String, String), String> {
    if args.first().map(String::as_str) != Some("set-role") {
        return Err("Unknown console command.".to_string());
    }
    let mut subject: Option<String> = None;
    let mut role: Option<String> = None;
    let mut rest = args[1..].iter();
    while let Some(flag) = rest.next() {
        let value = rest
            .next()
            .ok_or_else(|| format!("The {flag} flag needs a value."))?;
        match flag.as_str() {
            "--subject" => subject = Some(value.clone()),
            "--role" => role = Some(value.clone()),
            _ => return Err(format!("Unknown flag {flag}.")),
        }
    }
    let subject = subject.ok_or_else(|| "The --subject flag is required.".to_string())?;
    let role = role.ok_or_else(|| "The --role flag is required.".to_string())?;
    Ok((subject, role))
}

/// Change one subject's role in the local database. The database must already
/// exist, so a typo in the data directory cannot silently create an install.
pub fn set_role(database_path: &Path, subject: &str, role: &str) -> Result<String, String> {
    if !database_path.is_file() {
        return Err(
            "The database does not exist yet. Start the server once before using the console."
                .to_string(),
        );
    }
    let db = Db::open(database_path).map_err(|error| error.message)?;
    let changed = db
        .with_conn(|conn| scoped::console_set_role(conn, subject, role))
        .map_err(|error| error.message)?;
    Ok(format!(
        "subject {} in tenant {} is now {role}",
        subject.trim(),
        changed.tenant_id
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_narrow_console_command() {
        let args: Vec<String> = ["set-role", "--subject", "alice", "--role", "owner"]
            .iter()
            .map(|value| value.to_string())
            .collect();
        assert_eq!(parse(&args), Ok(("alice".to_string(), "owner".to_string())));

        assert!(parse(&["set-role", "--subject", "alice"].map(str::to_string)).is_err());
        assert!(
            parse(&["promote", "--subject", "alice", "--role", "owner"].map(str::to_string))
                .is_err()
        );
        assert!(
            parse(&["set-role", "--subject", "alice", "--bogus", "owner"].map(str::to_string))
                .is_err()
        );
    }

    #[test]
    fn console_does_not_create_a_missing_database() {
        let path =
            std::env::temp_dir().join(format!("marquee-console-missing-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let error = set_role(&path, "alice", "owner").expect_err("missing database");
        assert!(error.contains("does not exist"));
        assert!(!path.exists());
    }
}
