//! Interactive login on the terminal, before the TUI starts.

use std::io::{self, BufRead, IsTerminal, Write};
use tgrs_i18n::t;

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    terminal,
};
use qrcode::{QrCode, render::unicode::Dense1x2};
use tgrs_client::{Authenticator, Login};

#[cfg(test)]
mod tests;

/// Prompts on stdout and reads answers from stdin.
#[derive(Default)]
pub struct StdinAuthenticator {
    /// A QR code was shown already, so the next one replaces an expired one.
    qr_code_shown: bool,
    /// The unofficial client notice was printed already.
    notice_shown: bool,
    /// Stdin reached EOF, errored, or was interrupted with Ctrl+C; stop asking
    /// so the backend can shut down cleanly before the process exits.
    closed: bool,
    /// The user pressed Ctrl+C during masked password entry.
    interrupted: bool,
}

impl StdinAuthenticator {
    /// Whether the user cancelled sign-in with Ctrl+C during masked input.
    pub(crate) fn was_interrupted(&self) -> bool {
        self.interrupted
    }

    fn show_notice(&mut self) {
        if !std::mem::replace(&mut self.notice_shown, true) {
            println!("{}", t!("cli-sign-in-notice"));
        }
    }

    fn ask(&mut self, prompt: &str) -> String {
        print!("{prompt} ");
        let _ = io::stdout().flush();
        self.ask_after_prompt()
    }

    /// Like [`Self::ask`], but echoes `*` for every typed character.
    fn ask_secret(&mut self, prompt: &str) -> String {
        if !io::stdin().is_terminal() {
            return self.ask(prompt);
        }
        print!("{prompt} ");
        let _ = io::stdout().flush();
        let raw = match RawMode::enable() {
            Ok(raw) => raw,
            Err(err) => {
                tracing::error!("failed to hide the input: {err}");
                return self.ask_after_prompt();
            }
        };
        let keys = std::iter::from_fn(|| match event::read() {
            Ok(Event::Key(key)) => Some(Some(key)),
            Ok(_) => Some(None),
            Err(err) => {
                tracing::error!("failed to read from the terminal: {err}");
                None
            }
        })
        .flatten();
        let secret = read_masked(keys, &mut io::stdout());
        drop(raw);
        match secret {
            Some(secret) => secret,
            None => {
                // Ctrl+C: raw mode swallows SIGINT; close the backend cleanly
                // and let the caller return exit code 130.
                self.closed = true;
                self.interrupted = true;
                String::new()
            }
        }
    }

    fn ask_after_prompt(&mut self) -> String {
        let stdin = io::stdin();
        let mut reader = stdin.lock();
        let stdout = io::stdout();
        let mut out = stdout.lock();
        self.read_line_from(&mut reader, &mut out)
    }

    fn read_line_from(&mut self, reader: &mut impl BufRead, out: &mut impl Write) -> String {
        let mut input = String::new();
        match reader.read_line(&mut input) {
            Ok(0) => {
                // End of input (Ctrl+D): stop asking so TDLib closes cleanly
                let _ = writeln!(out);
                self.closed = true;
                String::new()
            }
            Ok(_) => input.trim().to_owned(),
            Err(err) => {
                tracing::error!("failed to read from stdin: {err}");
                eprintln!("tgrs: failed to read from stdin: {err}");
                self.closed = true;
                String::new()
            }
        }
    }
}

/// What was answered to the login prompt: `qr` (in any case) for a QR code,
/// anything else is a phone number.
pub(crate) fn parse_login(answer: &str) -> Login {
    if answer.trim().eq_ignore_ascii_case("qr") {
        Login::QrCode
    } else {
        Login::PhoneNumber(answer.trim().to_owned())
    }
}

/// `link` as a QR code of half-height blocks, with its quiet zone. With
/// `colors`, it's drawn black on white, as scanners expect even on a dark
/// terminal; without, dark modules are the terminal's text color.
pub(crate) fn qr_code_text(link: &str, colors: bool) -> Option<String> {
    let code = QrCode::new(link).ok()?;
    let text = code.render::<Dense1x2>().quiet_zone(true).build();
    if !colors {
        return Some(text);
    }
    Some(
        text.lines()
            .map(|line| format!("\x1b[30;107m{line}\x1b[0m"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// Restores the terminal when dropped, also on panic.
struct RawMode;

impl RawMode {
    fn enable() -> io::Result<Self> {
        terminal::enable_raw_mode().map(|()| Self)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}

/// Reads a line from `keys`, writing `*` to `out` for each character.
/// Backspace removes the last character and Ctrl+U the whole line. Returns
/// `None` on Ctrl+C.
pub(crate) fn read_masked(
    keys: impl IntoIterator<Item = KeyEvent>,
    out: &mut impl Write,
) -> Option<String> {
    let mut secret = String::new();
    for key in keys {
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => break,
            KeyCode::Char('c') if ctrl => {
                let _ = write!(out, "\r\n");
                let _ = out.flush();
                return None;
            }
            KeyCode::Char('u') if ctrl => {
                for _ in secret.chars() {
                    let _ = write!(out, "\x08 \x08");
                }
                secret.clear();
            }
            KeyCode::Char(_) if ctrl => {}
            KeyCode::Char(c) => {
                secret.push(c);
                let _ = write!(out, "*");
            }
            KeyCode::Backspace if secret.pop().is_some() => {
                let _ = write!(out, "\x08 \x08");
            }
            _ => {}
        }
        let _ = out.flush();
    }
    // Raw mode doesn't translate newlines
    let _ = write!(out, "\r\n");
    let _ = out.flush();
    Some(secret)
}

impl Authenticator for StdinAuthenticator {
    fn can_answer(&self) -> bool {
        !self.closed
    }

    fn login(&mut self) -> Login {
        self.show_notice();
        let answer = self.ask(t!("cli-sign-in-phone"));
        parse_login(&answer)
    }

    fn code(&mut self) -> String {
        self.ask(t!("cli-sign-in-code"))
    }

    fn email_address(&mut self) -> String {
        self.ask(t!("cli-sign-in-email"))
    }

    fn email_code(&mut self) -> String {
        self.ask(t!("cli-sign-in-email-code"))
    }

    fn password(&mut self) -> String {
        self.ask_secret(t!("cli-sign-in-password"))
    }

    fn registration(&mut self) -> (String, String) {
        let first = self.ask(t!("cli-sign-in-first-name"));
        if !self.can_answer() {
            return (String::new(), String::new());
        }
        let last = self.ask(t!("cli-sign-in-last-name"));
        (first, last)
    }

    fn confirm_link(&mut self, link: &str) {
        if std::mem::replace(&mut self.qr_code_shown, true) {
            println!("\n{}", t!("cli-sign-in-qr-expired"));
        } else {
            println!("{}", t!("cli-sign-in-qr"));
        }
        match qr_code_text(link, io::stdout().is_terminal()) {
            Some(code) => println!("{code}"),
            None => tracing::error!("the login link doesn't fit in a QR code"),
        }
        let safe_link = crate::ui::terminal::sanitize_terminal_line(link);
        println!("{}", t!("cli-sign-in-link", link = safe_link));
    }

    fn report_error(&mut self, message: &str) {
        eprintln!("{}", format_error(message));
    }
}

/// Formats an authentication error from the backend after stripping terminal
/// escape sequences and control characters.
pub(crate) fn format_error(message: &str) -> String {
    format!(
        "tgrs: {}",
        crate::ui::terminal::sanitize_terminal_line(message)
    )
}
