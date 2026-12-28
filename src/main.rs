mod app;
mod config;
mod http;
mod input;
mod lyrics;
mod model;
mod mpv;
mod playlist;
mod pulse;
mod sync;
#[cfg(test)]
mod testutil;
mod ui;
mod visualizer;
mod ytdlp;

use std::io::{self, Stdout};
use std::panic;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::Parser;
use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, SetTitle, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::app::App;
use crate::mpv::Mpv;

type Tui = Terminal<CrosstermBackend<Stdout>>;

fn main() {
    if let Err(error) = run() {
        eprintln!("TuiMu: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = Args::parse();

    if args.no_lyrics {
        println!("TuiMu: Lyrics fetching disabled");
    }
    if args.no_visualizer {
        println!("TuiMu: Visualizer disabled");
    }

    ytdlp::check_dependencies()?;
    let mpv = Mpv::spawn().context("could not start the mpv playback engine")?;

    // Resolve the startup playlist before the TUI takes over the terminal so
    // a bad name produces a plain error message.
    let startup_playlist = match &args.playlist {
        Some(name) => {
            let dir =
                playlist::playlists_dir().context("could not resolve the playlists directory")?;
            match playlist::load(&dir, name)? {
                Some(playlist) if !playlist.tracks.is_empty() => Some(playlist.tracks),
                _ => bail!("playlist \"{name}\" was not found or is empty"),
            }
        }
        None => None,
    };

    let mut terminal = init_terminal().context("could not initialize the terminal")?;
    install_panic_hook();

    let mut app = App::new(mpv, !args.no_lyrics, !args.no_visualizer);
    if let Some(tracks) = startup_playlist {
        app.start_with_tracks(tracks);
    }
    let result = event_loop(&mut terminal, &mut app);
    let restore_result = restore_terminal(&mut terminal);

    result.and(restore_result)
}

fn event_loop(terminal: &mut Tui, app: &mut App) -> Result<()> {
    while !app.should_quit {
        app.poll_background();
        terminal
            .draw(|frame| ui::draw(frame, app))
            .context("could not draw the interface")?;

        if event::poll(Duration::from_millis(80)).context("could not poll terminal events")? {
            match event::read().context("could not read terminal events")? {
                Event::Key(key) => app.handle_key(key),
                Event::Paste(text) => app.handle_paste(&text),
                Event::Resize(_, _) => {}
                _ => {}
            }
        } else {
            app.on_tick();
        }

        app.poll_background();
    }
    Ok(())
}

fn init_terminal() -> Result<Tui> {
    enable_raw_mode().context("could not enable raw mode")?;
    let mut stdout = io::stdout();

    // Set terminal to handle all keys including F keys and set the window title
    if let Err(error) = execute!(
        stdout,
        EnterAlternateScreen,
        EnableBracketedPaste,
        Hide,
        SetTitle("TuiMu")
    ) {
        let _ = disable_raw_mode();
        return Err(error).context("could not enter the alternate screen");
    }

    match Terminal::new(CrosstermBackend::new(stdout)) {
        Ok(terminal) => Ok(terminal),
        Err(error) => {
            let _ = disable_raw_mode();
            Err(error).context("could not create the ratatui terminal")
        }
    }
}

fn restore_terminal(terminal: &mut Tui) -> Result<()> {
    disable_raw_mode().ok();
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableBracketedPaste,
        Show
    )
    .context("could not restore the terminal")?;
    terminal
        .show_cursor()
        .context("could not show the cursor")?;
    Ok(())
}

fn install_panic_hook() {
    let original = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableBracketedPaste, Show);
        let _ = disable_raw_mode();
        original(info);
    }));
}

#[derive(Parser, Debug)]
#[command(
    name = "tuimu",
    about = "A fast, free terminal music player",
    version,
    author
)]
struct Args {
    #[arg(short, long, help = "Disable lyrics fetching")]
    no_lyrics: bool,

    #[arg(short, long, value_name = "NAME", help = "Start with a saved playlist")]
    playlist: Option<String>,

    #[arg(long, help = "Disable the audio visualizer")]
    no_visualizer: bool,
}
