//! Terminal front end for `rumpl play`: a position line and key controls.

use std::io::{IsTerminal, Write};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use rumpl::output::play::Player;

const HELP: &str =
  "space pause · ←/→ 5 s · ↓/↑ 30 s · home restart · l loop · q quit";

/// Raw terminal mode for single-key input, restored on drop (also when
/// unwinding from a panic).
struct RawMode;

impl RawMode {
  fn enable() -> Option<Self> {
    terminal::enable_raw_mode().ok().map(|()| RawMode)
  }
}

impl Drop for RawMode {
  fn drop(&mut self) {
    let _ = terminal::disable_raw_mode();
  }
}

/// Run `player` to the end (or until the user quits), showing the position
/// unless `quiet` and taking keys when stdin is a terminal.
pub fn run(player: Player, quiet: bool) -> Result<()> {
  let tty = std::io::stderr().is_terminal();
  let show = !quiet && tty;
  let raw = if tty && std::io::stdin().is_terminal() {
    RawMode::enable()
  } else {
    None
  };
  if !show && raw.is_none() {
    return player.wait();
  }
  if show && raw.is_some() {
    eprint!("{HELP}\r\n");
  }
  while !player.is_finished() {
    if show {
      draw(&player);
    }
    if raw.is_none() {
      thread::sleep(Duration::from_millis(100));
      continue;
    }
    if !event::poll(Duration::from_millis(100))? {
      continue;
    }
    let Event::Key(key) = event::read()? else {
      continue;
    };
    if key.kind == KeyEventKind::Release {
      continue;
    }
    let pos = player.position();
    match key.code {
      KeyCode::Char('q') | KeyCode::Esc => break,
      KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
        break;
      }
      KeyCode::Char(' ') | KeyCode::Char('p') => {
        player.toggle_pause();
      }
      KeyCode::Left => player.seek(pos - 5.0),
      KeyCode::Right => player.seek(pos + 5.0),
      KeyCode::Down => player.seek(pos - 30.0),
      KeyCode::Up => player.seek(pos + 30.0),
      KeyCode::Home | KeyCode::Char('0') => player.seek(0.0),
      KeyCode::Char('l') => player.set_looping(!player.is_looping()),
      _ => {}
    }
  }
  if show {
    draw(&player);
    eprint!("\r\n");
  }
  drop(raw);
  player.stop()
}

fn draw(player: &Player) {
  let (pos, len) = (player.position(), player.duration());
  let cols = terminal::size().map_or(80, |(c, _)| c as usize);
  let state = if player.is_paused() { "‖" } else { "▶" };
  let times = format!("{} / {}", clock(pos.min(len)), clock(len));
  let flags = if player.is_looping() { "  loop" } else { "" };
  let fixed = 2 + times.chars().count() + 2 + flags.len();
  let width = cols.saturating_sub(fixed + 1).min(40);
  let filled = if len > 0.0 {
    ((pos / len).clamp(0.0, 1.0) * width as f64).round() as usize
  } else {
    0
  };
  let bar = "━".repeat(filled) + &"─".repeat(width - filled);
  let mut err = std::io::stderr().lock();
  let _ = write!(err, "\r\x1b[2K{state} {times}  {bar}{flags}");
  let _ = err.flush();
}

/// `m:ss`, or `h:mm:ss` from an hour up.
fn clock(secs: f64) -> String {
  let s = secs.max(0.0) as u64;
  let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
  if h > 0 {
    format!("{h}:{m:02}:{s:02}")
  } else {
    format!("{m}:{s:02}")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn formats_clock() {
    assert_eq!(clock(0.0), "0:00");
    assert_eq!(clock(75.9), "1:15");
    assert_eq!(clock(3675.0), "1:01:15");
  }
}
