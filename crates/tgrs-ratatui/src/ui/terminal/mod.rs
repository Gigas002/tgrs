use {
    crate::app::{
        context::AppContext,
        event::{Event, normalize_key},
    },
    crossterm::{
        cursor,
        event::{
            DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
            Event as CrosstermEvent, EventStream, KeyEventKind, KeyboardEnhancementFlags,
            PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
        },
        terminal::{EnterAlternateScreen, LeaveAlternateScreen},
    },
    futures::StreamExt,
    ratatui::{Terminal, backend::CrosstermBackend},
    std::{
        io::{self, Stderr},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    },
    tokio::{
        sync::mpsc::{UnboundedReceiver, UnboundedSender, error::SendError},
        task::JoinHandle,
    },
};

/// Whether the keyboard enhancement flags were pushed and must be popped.
static KEYBOARD_ENHANCED: AtomicBool = AtomicBool::new(false);

/// `TuiBackend` is a struct that represents the backend for the user interface.
/// It is responsible for managing the terminal and buffering events for
/// processing.
pub struct TuiBackend {
    /// A terminal instance that is used to render the user interface.
    pub terminal: Terminal<CrosstermBackend<Stderr>>,
    /// A join handle that represents the task for processing events.
    pub task: JoinHandle<Result<(), SendError<Event>>>,
    /// An unbounded sender that can send events for processing.
    /// This is used to send events from the terminal to the event queue.
    pub event_tx: UnboundedSender<Event>,
    /// An unbounded receiver that can receive events for processing.
    /// This is used to receive events from the event queue for processing.
    /// The main loop consumes events from this queue calling the next method.
    pub event_rx: UnboundedReceiver<Event>,
    /// A boolean flag that represents whether the mouse is enabled or not.
    pub mouse: bool,
    /// A boolean flag that represents whether the paste mode is enabled or
    /// not.
    pub paste: bool,
}

impl TuiBackend {
    /// Create a new instance of the `TuiBackend` struct.
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Result<Self, io::Error>` - An Ok result containing the new instance
    ///   of the `TuiBackend` struct or an error.
    pub fn new(app_context: Arc<AppContext>) -> Result<Self, std::io::Error> {
        tracing::info!("Creating TuiBackend");
        let mouse = app_context.app_config().mouse_support;
        let paste = app_context.app_config().paste_support;
        let terminal = Terminal::new(CrosstermBackend::new(std::io::stderr()))?;
        let task: JoinHandle<Result<(), SendError<Event>>> =
            tokio::spawn(async { Err(SendError(Event::Init)) });
        let (event_tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
        Ok(Self {
            terminal,
            task,
            event_rx,
            event_tx,
            mouse,
            paste,
        })
    }
    /// Enter the user interface and start processing events.
    /// This will enable the raw mode for the terminal and switch to the
    /// alternate screen.
    ///
    /// # Returns
    /// * `Result<(), io::Error>` - An Ok result or an error.
    pub fn enter(&mut self) -> Result<(), io::Error> {
        match crossterm::terminal::enable_raw_mode() {
            Ok(_) => tracing::info!("Raw mode enabled"),
            Err(e) => tracing::error!("Error enabling raw mode: {}", e),
        }
        match crossterm::execute!(
            std::io::stderr(),
            EnterAlternateScreen,
            // cursor::Hide
        ) {
            Ok(_) => tracing::info!("Alternate screen enabled"),
            Err(e) => tracing::error!("Error enabling alternate screen: {}", e),
        };
        // Like concord: terminals with the kitty keyboard protocol then report
        // Shift/Ctrl+Enter (newlines in the prompt); others ignore the request
        if crossterm::execute!(
            std::io::stderr(),
            PushKeyboardEnhancementFlags(
                KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                    | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
            )
        )
        .is_ok()
        {
            KEYBOARD_ENHANCED.store(true, Ordering::Release);
        }
        if self.mouse {
            crossterm::execute!(std::io::stderr(), EnableMouseCapture)?;
        }
        if self.paste {
            crossterm::execute!(std::io::stderr(), EnableBracketedPaste)?;
        }
        // Ask the terminal how it draws images now, before the event reader
        // takes stdin: a query racing it loses the answer or eats keys
        #[cfg(feature = "media-preview")]
        tgrs_ratatui_ui::atoms::image::query_terminal();
        self.start();
        Ok(())
    }
    /// Exit the user interface and stop processing events.
    /// This will disable the raw mode for the terminal and switch back to the
    /// main screen.
    ///
    /// # Arguments
    /// * `mouse` - A boolean flag that represents whether the mouse was enabled
    ///   during the execution and need to be disabled.
    /// * `paste` - A boolean flag that represents whether the paste mode was
    ///   enabled during the execution and need to be disabled.
    ///
    /// # Returns
    /// * `Result<(), io::Error>` - An Ok result or an error.
    pub fn force_exit(mouse: bool, paste: bool) -> Result<(), std::io::Error> {
        if KEYBOARD_ENHANCED.swap(false, Ordering::AcqRel) {
            let _ = crossterm::execute!(std::io::stderr(), PopKeyboardEnhancementFlags);
        }
        crossterm::terminal::disable_raw_mode()?;
        tracing::info!("Raw mode disabled");
        crossterm::execute!(std::io::stderr(), LeaveAlternateScreen, cursor::Show)?;
        tracing::info!("Alternate screen disabled");
        if mouse {
            crossterm::execute!(std::io::stderr(), DisableMouseCapture)?;
            tracing::info!("Mouse disabled");
        }
        if paste {
            crossterm::execute!(std::io::stderr(), DisableBracketedPaste)?;
            tracing::info!("Paste disabled");
        }
        Ok(())
    }
    /// Exit the user interface and stop processing events.
    /// This will disable the raw mode for the terminal and switch back to the
    /// main screen.
    ///
    /// # Returns
    /// * `Result<(), io::Error>` - An Ok result or an error.
    pub fn exit(&self) {
        match TuiBackend::force_exit(self.mouse, self.paste) {
            Ok(_) => tracing::info!("Tui backend exited"),
            Err(e) => tracing::error!("Error exiting tui backend: {}", e),
        }
    }
    /// Suspend the user interface and stop processing events.
    /// This will disable the raw mode for the terminal and switch back to the
    /// main screen.
    ///
    /// # Returns
    /// * `Result<(), io::Error>` - An Ok result or an error.
    #[cfg(unix)]
    pub fn suspend(&mut self) -> Result<(), std::io::Error> {
        tracing::info!("Suspending TuiBackend");
        self.exit();
        signal_hook::low_level::raise(signal_hook::consts::signal::SIGTSTP)?;
        Ok(())
    }
    /// Hands the terminal to another program, e.g. an editor: stops reading
    /// events, so that the program gets the keys, and restores the terminal.
    /// [`Self::enter`] takes it back.
    pub async fn release(&mut self) {
        tracing::info!("Releasing the terminal");
        self.task.abort();
        // Dropping the event stream stops crossterm's reader before the
        // program starts reading
        let _ = (&mut self.task).await;
        self.exit();
    }
    /// Resume the user interface and start processing events.
    ///
    /// # Returns
    /// * `Result<(), io::Error>` - An Ok result or an error.
    #[cfg(unix)]
    pub fn resume(&mut self) -> Result<(), std::io::Error> {
        tracing::info!("Resuming TuiBackend");
        self.enter()?;
        Ok(())
    }
    /// Enable or disable the mouse for the user interface.
    /// By default, the mouse is disabled.
    ///
    /// # Arguments
    /// * `mouse` - A boolean flag that represents whether the mouse is enabled
    ///   or not.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `TuiBackend` struct.
    pub fn with_mouse(mut self, mouse: bool) -> Self {
        self.mouse = mouse;
        self
    }
    /// Enable or disable the paste mode for the user interface.
    /// By default, the paste mode is disabled.
    ///
    /// # Arguments
    /// * `paste` - A boolean flag that represents whether the paste mode is
    ///   enabled or not.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `TuiBackend` struct.
    pub fn with_paste(mut self, paste: bool) -> Self {
        self.paste = paste;
        self
    }
    /// Send an event asynchronously for processing.
    /// This will pop from the event queue the first event that is ready and
    /// return it. If no event is available, this will sleep until an event
    /// is available.
    ///
    /// # Returns
    /// * `Option<Event>` - An optional event that is ready for processing.
    pub async fn next(&mut self) -> Option<Event> {
        self.event_rx.recv().await
    }
    /// Non-blocking receive: returns an event if one is queued, otherwise `None`.
    pub fn try_next(&mut self) -> Option<Event> {
        self.event_rx.try_recv().ok()
    }
    /// Start processing events asynchronously.
    /// This will spawn a new task that will process events.
    /// The task will listen for events from the terminal and send them to the
    /// event queue for processing.
    fn start(&mut self) {
        let event_tx = self.event_tx.clone();
        self.task = tokio::spawn(async move {
            let mut reader = EventStream::new();
            event_tx.send(Event::Init)?;
            loop {
                match reader.next().await {
                    Some(Ok(event)) => {
                        match event {
                            CrosstermEvent::Key(key) => {
                                // Only handle presses; ignore repeat/release events.
                                if key.kind == KeyEventKind::Press {
                                    let (code, modifiers) = normalize_key(key.code, key.modifiers);
                                    event_tx.send(Event::Key(code, modifiers))?;
                                }
                            }
                            CrosstermEvent::Mouse(mouse) => {
                                event_tx.send(Event::Mouse(mouse))?;
                            }
                            CrosstermEvent::Resize(width, height) => {
                                event_tx.send(Event::Resize(width, height))?;
                            }
                            CrosstermEvent::FocusLost => {
                                event_tx.send(Event::FocusLost)?;
                            }
                            CrosstermEvent::FocusGained => {
                                event_tx.send(Event::FocusGained)?;
                            }
                            CrosstermEvent::Paste(text) => {
                                event_tx.send(Event::Paste(text))?;
                            }
                        }
                    }
                    // If the terminal event stream ends or errors, don't panic.
                    // Panicking here can leave the terminal in raw/alt-screen state
                    // which looks like the app "froze".
                    Some(Err(e)) => {
                        tracing::error!("TUI event stream error: {e:?}");
                        // Back off a bit to avoid a hot loop if the stream is failing repeatedly.
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    None => {
                        tracing::warn!("TUI event stream ended");
                        break;
                    }
                }
            }
            Ok(())
        });
    }
}

/// Strips terminal escape sequences (CSI, OSC, DCS/PM/APC/SOS, 2-byte ESC) and
/// C0/C1 control characters from untrusted text so remote strings cannot inject
/// terminal commands.
///
/// When `multiline` is `true`, `\n` (including `\r\n`) is preserved; otherwise
/// line breaks are flattened to spaces. Tabs become spaces; normal Unicode
/// (including emoji ZWJ and combining marks) is kept intact.
fn sanitize_terminal(input: &str, multiline: bool) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // 7-bit ESC introducer
            '\x1b' => match chars.peek().copied() {
                // CSI: ESC [ params intermediates final (0x40..=0x7E)
                Some('[') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                // OSC: ESC ] ... (BEL | ST)
                // DCS / SOS / PM / APC: ESC P/X/^/_ ... ST
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    let is_osc = chars.next() == Some(']');
                    while let Some(ch) = chars.next() {
                        if ch == '\u{009c}' || (is_osc && ch == '\x07') {
                            break;
                        }
                        if ch == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                // Two-byte escape sequence (e.g. ESC c, ESC 7, ESC =); skip one non-control byte.
                Some(next) if !next.is_control() => {
                    chars.next();
                }
                _ => {}
            },
            // 8-bit CSI
            '\u{009b}' => {
                for ch in chars.by_ref() {
                    if ('@'..='~').contains(&ch) {
                        break;
                    }
                }
            }
            // 8-bit OSC / DCS / SOS / PM / APC
            '\u{009d}' | '\u{0090}' | '\u{0098}' | '\u{009e}' | '\u{009f}' => {
                let is_osc = c == '\u{009d}';
                while let Some(ch) = chars.next() {
                    if ch == '\u{009c}' || (is_osc && ch == '\x07') {
                        break;
                    }
                    if ch == '\x1b' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            '\r' => {
                if !multiline {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    out.push(' ');
                }
            }
            '\n' => {
                if multiline {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            '\t' => out.push(' '),
            ch if ch.is_control() => {}
            ch => out.push(ch),
        }
    }
    out
}

/// Strips ANSI escape sequences and C0/C1 control characters from multiline text,
/// preserving `\n` line breaks.
pub fn sanitize_terminal_text(input: &str) -> String {
    sanitize_terminal(input, true)
}

/// Strips ANSI escape sequences, C0/C1 control characters, and line breaks for
/// single-line terminal surfaces (window titles, headers, errors).
pub fn sanitize_terminal_line(input: &str) -> String {
    sanitize_terminal(input, false)
}

/// Saves the terminal's title on its stack (xterm), to restore on exit;
/// terminals without a stack ignore it.
pub fn save_window_title() {
    let _ = io::Write::write_all(&mut std::io::stderr(), b"\x1b[22;0t");
}

/// Sets the terminal's title, stripping any control or escape sequences first.
pub fn set_window_title(title: &str) {
    let clean = sanitize_terminal_line(title);
    if let Err(e) = crossterm::execute!(std::io::stderr(), crossterm::terminal::SetTitle(clean)) {
        tracing::warn!("failed to set the window title: {e}");
    }
}

/// Restores the title saved by [`save_window_title`].
pub fn restore_window_title() {
    let _ = io::Write::write_all(&mut std::io::stderr(), b"\x1b[23;0t");
}

impl crate::ui::events::Events for TuiBackend {
    async fn next(&mut self) -> Option<Event> {
        TuiBackend::next(self).await
    }

    fn try_next(&mut self) -> Option<Event> {
        TuiBackend::try_next(self)
    }
}

#[cfg(test)]
mod tests;
