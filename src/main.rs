mod app;
mod bubble;
mod config;
mod creature;
mod kdl_parse;
mod reef_data;
mod render;
mod world;

use std::{io, path::PathBuf};

use clap::{Parser, Subcommand};
use color_eyre::eyre::Result;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
};

use crate::{
    app::{App, CreatureColorMode},
    reef_data::{ReefData, WriteMode, write_defaults},
};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "A colorful terminal aquarium",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Load a config directory or a specific KDL file.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Color mode for creatures.
    #[arg(long, value_enum, default_value = "256", overrides_with = "colors")]
    colors: CreatureColorMode,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Write the bundled reef configuration and art.
    Config {
        #[command(subcommand)]
        action: ConfigCommand,
    },
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Write defaults to a directory that does not exist yet.
    New { dir: PathBuf },
    /// Write defaults, replacing existing files at the bundled paths.
    Overwrite { dir: PathBuf },
    /// Write only missing files.
    Update { dir: PathBuf },
}

fn main() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();
    if let Some(Command::Config { action }) = cli.command {
        let (dir, mode) = match action {
            ConfigCommand::New { dir } => (dir, WriteMode::New),
            ConfigCommand::Overwrite { dir } => (dir, WriteMode::Overwrite),
            ConfigCommand::Update { dir } => (dir, WriteMode::Update),
        };
        return write_defaults(&dir, mode);
    }

    let data = ReefData::discover(cli.config.as_deref())?;
    run_reef(data, cli.colors)
}

fn run_reef(data: ReefData, colors: CreatureColorMode) -> Result<()> {
    let mut terminal = ratatui::init();
    let mut mouse_enabled = false;

    let result = (|| -> Result<()> {
        let mut stdout = io::stdout();
        execute!(stdout, EnableMouseCapture)?;
        mouse_enabled = true;

        let launch_size = terminal.size()?;
        let launch_area = ratatui::layout::Rect::new(0, 0, launch_size.width, launch_size.height);
        let mut app = App::new_with_color_mode(data, launch_area, colors);
        app.run(&mut terminal)
    })();

    if mouse_enabled {
        let mut stdout = io::stdout();
        if let Err(error) = execute!(stdout, DisableMouseCapture)
            && result.is_ok()
        {
            ratatui::restore();
            return Err(error.into());
        }
    }

    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command};

    use kdl::KdlDocument;

    use super::*;
    use crate::kdl_parse::format_parse_error;

    #[test]
    fn colors_flag_defaults_to_256() {
        assert_eq!(
            Cli::try_parse_from(["reefs"])
                .expect("empty args parse")
                .colors,
            CreatureColorMode::Indexed256
        );
    }

    #[test]
    fn parses_colors_flag_values() {
        assert_eq!(
            Cli::try_parse_from(["reefs", "--colors", "16"])
                .expect("16 colors parses")
                .colors,
            CreatureColorMode::Ansi16
        );
        assert_eq!(
            Cli::try_parse_from(["reefs", "--colors=256"])
                .expect("256 colors parses")
                .colors,
            CreatureColorMode::Indexed256
        );
        assert_eq!(
            Cli::try_parse_from(["reefs", "--colors", "true"])
                .expect("truecolor parses")
                .colors,
            CreatureColorMode::TrueColor
        );
    }

    #[test]
    fn rejects_unsupported_colors_flag_values() {
        assert!(Cli::try_parse_from(["reefs", "--colors", "8"]).is_err());
    }

    #[test]
    fn all_repo_kdl_files_parse() {
        let mut failures = Vec::new();

        for path in repo_kdl_files() {
            let source = match fs::read_to_string(&path) {
                Ok(source) => source,
                Err(error) => {
                    failures.push(format!("{}: read failed: {error}", path.display()));
                    continue;
                }
            };

            if let Err(error) = source.parse::<KdlDocument>() {
                failures.push(format_parse_error(&path, &source, &error));
            }
        }

        assert!(
            failures.is_empty(),
            "KDL parse failures:\n{}",
            failures.join("\n")
        );
    }

    fn repo_kdl_files() -> Vec<PathBuf> {
        let output = Command::new("rg")
            .args(["--files", "-g", "*.kdl"])
            .output()
            .expect("rg is available for repo file discovery");
        assert!(
            output.status.success(),
            "rg failed while listing KDL files: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(PathBuf::from)
            .collect()
    }
}
