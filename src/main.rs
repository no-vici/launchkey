mod config;
mod desktop;
mod frecency;
mod launcher;
mod modes;
mod ui;

use anyhow::Result;
use clap::Parser;
use std::io::{self, BufRead};
use ui::{run_tui, App, AppOutcome};

#[derive(Parser, Debug)]
#[command(name = "launchkey", version, about = "Sub-10ms TUI floating popup launcher")]
struct Cli {
    /// Read newline-separated items from stdin and print the selection to stdout
    #[arg(long)]
    dmenu: bool,

    /// Start directly in calculator mode (=)
    #[arg(long)]
    calc: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let dmenu_items = if cli.dmenu {
        let stdin = io::stdin();
        stdin
            .lock()
            .lines()
            .map_while(Result::ok)
            .filter(|l| !l.is_empty())
            .collect()
    } else {
        Vec::new()
    };

    let mut entries = if cli.dmenu {
        Vec::new()
    } else {
        desktop::scan_desktop_entries()
    };

    let overrides = config::OverridesStore::load();
    for entry in &mut entries {
        if let Some(cmd) = overrides.commands.get(&entry.id) {
            entry.exec = cmd.clone();
        }
    }

    let initial_query = if cli.calc { "= ".to_string() } else { String::new() };
    let frecency = frecency::FrecencyStore::load();
    let app = App::new(entries, dmenu_items, cli.dmenu, initial_query, frecency, overrides);

    match run_tui(app)? {
        AppOutcome::DmenuSelected(val) => println!("{val}"),
        AppOutcome::Launched | AppOutcome::Quit => {}
    }

    Ok(())
}
