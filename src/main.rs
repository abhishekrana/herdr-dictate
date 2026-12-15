//! Command-line entry point. Every subcommand is a plain function over the
//! library, so Herdr invoking it from a keybinding and a user running it in a
//! shell take the same path.

use std::io::Read;
use std::process::ExitCode;

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand};
use herdr_dictate::{
    capture, config, context::Context, doctor, engine, indicator::Indicator, ipc::Client, link,
    live, model, server, session, session::MachineRef, session::Phase, session::Session,
    settings::Settings, setup, sink, sink::Delivery, sink::Sink, watch,
};

#[derive(Parser)]
#[command(
    name = "herdr-dictate",
    version,
    about = "Local dictation into the focused Herdr pane"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start recording, or stop and insert the transcript.
    Toggle {
        /// Press Enter once the transcript lands.
        #[arg(long)]
        submit: bool,
        /// Read a 16 kHz mono WAV in real time instead of the microphone,
        /// ending when the file does. For testing without a microphone.
        #[arg(long, value_name = "FILE")]
        from_wav: Option<std::path::PathBuf>,
    },
    /// Read a transcript on stdin and type it into the target pane.
    Deliver {
        #[arg(long)]
        submit: bool,
    },
    /// Bind the keys this plugin needs, asking first; fetch the model; then run
    /// doctor. Exits non-zero when doctor fails.
    Setup {
        /// Write the bindings without asking.
        #[arg(long, conflicts_with = "print")]
        apply: bool,
        /// Show the bindings, and change and fetch nothing.
        #[arg(long)]
        print: bool,
    },
    /// Record to a WAV file, to check the microphone path.
    Record {
        #[arg(long, value_name = "FILE")]
        out: std::path::PathBuf,
        /// Stop after this many seconds regardless of silence.
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    /// Transcribe a 16 kHz mono WAV file.
    Transcribe { file: std::path::PathBuf },
    /// Download and verify the configured model, unless it is on disk already,
    /// so the first dictation does not wait for it. Prints its path.
    Fetch,
    /// Hold the model resident, serving transcriptions until idle.
    Serve,
    /// Stop a running model server.
    ServeStop,
    /// Turn live typing on or off, overriding `[chunking] enabled` until
    /// toggled back.
    ToggleChunking,
    /// Print one chip for the Herdr tab bar.
    Status,
    /// Print the dictation state as JSON lines - the phase, and the microphone
    /// level while recording - each time it changes, until stdout closes.
    Watch,
    /// Report the wiring this plugin depends on.
    Doctor,
    /// Open the shared ssh connection to the selected machine, so the next
    /// dictation does not pay for a handshake.
    Warm,
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("HERDR_DICTATE_LOG")
                // transcribe.cpp narrates every load and decode at info.
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,transcribe_cpp=warn")),
        )
        .with_writer(std::io::stderr)
        // Herdr's plugin log and the server's log file are read as plain text.
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();

    match run() {
        Ok(code) => code,
        Err(err) => {
            // Herdr captures plugin stderr into `herdr plugin log list`.
            tracing::error!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode> {
    let command = Cli::parse().command;
    link::refresh();
    match command {
        Command::Toggle { submit, from_wav } => {
            let source = from_wav.map_or(capture::Source::Microphone, capture::Source::Wav);
            toggle(submit, &source)
        }
        Command::Deliver { submit } => deliver(submit).map(|()| ExitCode::SUCCESS),
        Command::Setup { apply, print } => {
            let mode = match (apply, print) {
                (true, _) => setup::Mode::Apply,
                (_, true) => setup::Mode::Print,
                _ => setup::Mode::Ask,
            };
            let path = config::config_path()?;
            setup::run(mode, &path, &mut std::io::stdout()).context("writing the keybindings")?;
            if mode == setup::Mode::Print {
                return Ok(ExitCode::SUCCESS);
            }
            // The model is the other thing a first dictation would wait for, and
            // doctor says whether the rest - the microphone, the GPU - is in place.
            println!("\nmodel");
            fetch()?;
            println!();
            Ok(run_doctor())
        }
        Command::Record { out, seconds } => record(&out, seconds).map(|()| ExitCode::SUCCESS),
        Command::Transcribe { file } => transcribe(&file).map(|()| ExitCode::SUCCESS),
        Command::Fetch => fetch().map(|()| ExitCode::SUCCESS),
        Command::Serve => {
            let settings = Settings::load().context("reading the plugin config")?;
            server::serve(&settings).context("serving")?;
            Ok(ExitCode::SUCCESS)
        }
        Command::ServeStop => {
            let stopped = server::stop().context("stopping the server")?;
            println!("{}", if stopped { "stopped" } else { "not running" });
            Ok(ExitCode::SUCCESS)
        }
        Command::ToggleChunking => toggle_chunking().map(|()| ExitCode::SUCCESS),
        Command::Status => status().map(|()| ExitCode::SUCCESS),
        Command::Watch => run_watch().map(|()| ExitCode::SUCCESS),
        Command::Doctor => Ok(run_doctor()),
        Command::Warm => warm().map(|()| ExitCode::SUCCESS),
    }
}

/// One chip for the tab bar; an unreadable config falls back to the defaults.
fn status() -> Result<()> {
    let text = Settings::load().unwrap_or_default().status;
    let chip = match session::peek().context("reading the dictation state")? {
        Some(session) if session.phase == Phase::Transcribing => text.transcribing,
        Some(_) => text.recording,
        None => text.idle,
    };
    println!("{chip}");
    Ok(())
}

/// Follow the dictation state on stdout until it closes or a signal arrives.
fn run_watch() -> Result<()> {
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, std::sync::Arc::clone(&stop))
            .context("registering the stop signals")?;
    }
    let dir = session::state_dir().context("finding the state directory")?;
    let watchers = watch::watchers_dir().context("finding the watchers directory")?;
    let stdout = std::io::stdout();
    // A reader that closed a pipe shows as an error on it, which polling sees
    // without writing anything.
    let hangup = || {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let mut fds = [PollFd::new(&stdout, PollFlags::empty())];
        poll(&mut fds, Some(&Timespec::default())).is_ok()
            && fds[0].revents().intersects(PollFlags::ERR | PollFlags::HUP)
    };
    watch::run(&dir, &watchers, &mut stdout.lock(), &stop, hangup).context("watching")
}

/// Long enough to read, short enough to expire on its own.
const FLASH: std::time::Duration = std::time::Duration::from_secs(5);

/// A pane label is a few words wide, so say what broke and leave the detail to
/// the log.
fn warning(err: &herdr_dictate::Error) -> String {
    let detail = err.to_string();
    let detail = detail.split(':').next().unwrap_or("unreachable").trim();
    format!("⚠ dictate: {detail} unreachable")
}

/// A dictation is two invocations: the first records, the second stops it.
fn toggle(submit: bool, source: &capture::Source) -> Result<ExitCode> {
    if let Some(running) = session::live()? {
        session::stop(&running).context("stopping the recorder")?;
        tracing::info!(pid = running.pid, "stopping");
        return Ok(ExitCode::SUCCESS);
    }

    let client = Client::from_env().context("connecting to Herdr")?;
    let settings = Settings::load().context("reading the plugin config")?;
    let local_pane = match Context::from_env()?.target_pane() {
        Some(pane) => pane,
        None => client
            .focused_pane()
            .context("asking Herdr which pane is focused")?,
    };

    // Resolving before the microphone opens is what makes an unreachable
    // machine cost an error rather than a transcript. Nothing below may move
    // past capture::record.
    let latch = match sink::selected(&settings.remote) {
        Ok(Some(latch)) => latch,
        Ok(None) => sink::Latch::local(Sink::Local(client.clone()), local_pane),
        Err(err) => {
            // An error only reaches the plugin log, which nobody is reading
            // when a keypress does nothing. Never a fallback: no transcript
            // goes anywhere local.
            let _ = client.set_pane_label(&local_pane, &warning(&err), FLASH);
            return Err(err.into());
        }
    };
    let (sink, pane) = (latch.sink, latch.pane);

    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, std::sync::Arc::clone(&stop))
        .context("registering the stop signal")?;

    // Both cleared on drop, however this function leaves.
    let mut active = session::Active::begin(Session {
        pid: std::process::id(),
        pane: pane.clone(),
        submit,
        phase: Phase::Recording,
        machine: latch.machine.map(|m| MachineRef {
            id: m.id,
            label: m.label,
        }),
    })?;
    // Decided once, so a dictation keeps the mode it started in.
    let live = settings.server.enabled && live::enabled(settings.chunking.enabled);
    tracing::info!(%pane, submit, at = sink.describe(), live, "recording");
    let indicator = Indicator::show(sink.clone(), pane.clone(), Phase::Recording);
    if live {
        return type_live(
            &settings,
            source,
            stop,
            &sink,
            &pane,
            submit,
            indicator,
            &mut active,
        );
    }
    let recording = capture::record(source, settings.silence.into(), stop, |recorded| {
        active.hear(recorded)
    })
    .context("recording")?;
    log_recorded(&recording, &settings);
    if recording.samples.is_empty() {
        tracing::info!("nothing recorded");
        return Ok(ExitCode::SUCCESS);
    }

    indicator.set(Phase::Transcribing);
    active.transcribing();
    let transcribing = std::time::Instant::now();
    let served = settings
        .server
        .enabled
        .then(|| server::try_transcribe(&recording.samples))
        .flatten();
    let warmed = served.is_some();
    let text = match served {
        Some(text) => text,
        None => {
            let mut engine = engine::build(&settings.engine, &mut std::io::stderr())
                .context("loading the engine")?;
            engine
                .transcribe(&recording.samples)
                .context("transcribing")?
        }
    };
    let transcribe_ms = transcribing.elapsed().as_millis();
    if text.is_empty() {
        tracing::info!(
            secs = recording.duration().as_secs_f64(),
            stopped_by = ?recording.stopped_by,
            heard_speech = recording.heard_speech,
            warm = warmed,
            transcribe_ms,
            "no speech"
        );
        return Ok(ExitCode::SUCCESS);
    }

    // Cleared before the words arrive, not after.
    drop(indicator);

    // strip_non_speech collapses whitespace, so a dictated newline cannot
    // submit the prompt; only --submit presses Enter.
    let handed_over = std::time::Instant::now();
    let delivery = match sink.deliver(&pane, &text, submit) {
        Ok(delivery) => delivery,
        Err(err) => {
            let kept = session::keep_undelivered(&text)?;
            return Err(
                anyhow::Error::new(err).context(format!("the words are in {}", kept.display()))
            );
        }
    };
    if delivery == Delivery::AgentGone {
        tracing::warn!(%pane, "the agent had gone, so the words were left unsent");
    }
    tracing::info!(
        %pane,
        at = sink.describe(),
        chars = text.len(),
        ?delivery,
        ms = handed_over.elapsed().as_millis(),
        stopped_by = ?recording.stopped_by,
        warm = warmed,
        transcribe_ms,
        "delivered"
    );

    // Started after delivering, never before: two copies of the model loading
    // at once would slow down the dictation that is paying for it.
    if settings.server.enabled
        && !warmed
        && let Err(err) = server::spawn()
    {
        tracing::debug!(%err, "could not start the model server");
    }
    Ok(ExitCode::SUCCESS)
}

/// Loudness against the threshold is what tells a muted or distant microphone
/// from speech the model then dropped.
fn log_recorded(recording: &capture::Recording, settings: &Settings) {
    tracing::info!(
        secs = recording.duration().as_secs_f64(),
        stopped_by = ?recording.stopped_by,
        heard_speech = recording.heard_speech,
        loudest = recording.loudest.round(),
        threshold = settings.silence.threshold,
        "recorded"
    );
}

/// Type each chunk at the speaker's pauses while recording, then the tail.
#[allow(clippy::too_many_arguments)]
fn type_live(
    settings: &Settings,
    source: &capture::Source,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    sink: &Sink,
    pane: &str,
    submit: bool,
    indicator: Indicator,
    active: &mut session::Active,
) -> Result<ExitCode> {
    // Started now, it has loaded the model by the time the first chunk closes.
    let mut starting = if server::is_running() {
        None
    } else {
        server::spawn()
            .inspect_err(|err| tracing::debug!(%err, "could not start the model server"))
            .ok()
    };
    let engine_config = settings.engine.clone();
    let mut fallback: Option<Box<dyn engine::Engine>> = None;
    let transcribe = move |samples: &[i16]| {
        // Waiting for the server this dictation started, rather than loading a
        // second copy of the model beside it, unless it exits first.
        if let Some(server) = &mut starting {
            while !server::is_running() && matches!(server.try_wait(), Ok(None)) {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            starting = None;
        }
        if let Some(text) = server::try_transcribe(samples) {
            return Ok(text);
        }
        // The server went away mid-dictation, so the rest is transcribed here.
        let engine = match &mut fallback {
            Some(engine) => engine,
            None => fallback.insert(engine::build(&engine_config, &mut std::io::stderr())?),
        };
        engine.transcribe(samples)
    };
    let deliver = {
        let (sink, pane) = (sink.clone(), pane.to_owned());
        move |text: &str| sink.deliver(&pane, text, false).map(|_| ())
    };

    let mut typing = live::Live::start(settings.chunking.into(), transcribe, deliver);
    let recording = capture::record(source, settings.silence.into(), stop, |recorded| {
        typing.hear(recorded);
        active.hear(recorded);
    })
    .context("recording")?;
    log_recorded(&recording, settings);

    indicator.set(Phase::Transcribing);
    active.transcribing();
    let stopped = std::time::Instant::now();
    let typed = typing.finish(&recording.samples);
    let tail_ms = stopped.elapsed().as_millis();
    drop(indicator);

    if let Some(err) = typed.error {
        let mut err = anyhow::Error::new(err);
        if typed.lost > 0 {
            err = err.context(format!("{} chunk(s) could not be transcribed", typed.lost));
        }
        if !typed.undelivered.is_empty() {
            let kept = session::keep_undelivered(&typed.undelivered)?;
            err = err.context(format!("words not typed are in {}", kept.display()));
        }
        return Err(err);
    }
    if typed.chunks == 0 {
        tracing::info!(
            secs = recording.duration().as_secs_f64(),
            stopped_by = ?recording.stopped_by,
            heard_speech = recording.heard_speech,
            tail_ms,
            "no speech"
        );
        return Ok(ExitCode::SUCCESS);
    }

    let delivery = if submit {
        sink.submit(pane).context("pressing Enter")?
    } else {
        Delivery::Typed
    };
    if delivery == Delivery::AgentGone {
        tracing::warn!(%pane, "the agent had gone, so the words were left unsent");
    }
    tracing::info!(
        %pane,
        at = sink.describe(),
        chunks = typed.chunks,
        chars = typed.chars,
        ?delivery,
        stopped_by = ?recording.stopped_by,
        tail_ms,
        "delivered"
    );
    Ok(ExitCode::SUCCESS)
}

/// Flip live typing, and say which way it went.
fn toggle_chunking() -> Result<()> {
    let settings = Settings::load().context("reading the plugin config")?;
    let on = live::toggle(settings.chunking.enabled).context("saving the live typing setting")?;
    let (title, body) = match (on, settings.server.enabled) {
        (true, true) => ("Dictate: live typing on", "Words are typed at each pause."),
        (true, false) => (
            "Dictate: live typing on",
            "It needs [server] enabled; until then words arrive when you stop.",
        ),
        (false, _) => ("Dictate: live typing off", "Words are typed when you stop."),
    };
    tracing::info!(on, "live typing");
    println!("{title}. {body}");
    // Outside Herdr there is no toast to show, and the line above says it.
    if let Ok(client) = Client::from_env()
        && let Err(err) = client.notify(title, body)
    {
        tracing::warn!(%err, "toast not shown");
    }
    Ok(())
}

/// Open the shared ssh connection ahead of a dictation.
///
/// An optimisation, never a dependency: a cold connection costs latency the
/// user spends speaking anyway, so failing here is not worth reporting as a
/// failure of anything.
fn warm() -> Result<()> {
    let started = std::time::Instant::now();
    let settings = Settings::load().context("reading the plugin config")?;
    match sink::selected(&settings.remote) {
        Ok(Some(latch)) => tracing::info!(
            at = latch.sink.describe(),
            pane = %latch.pane,
            ms = started.elapsed().as_millis(),
            "warm"
        ),
        Ok(None) => tracing::info!("no machine selected"),
        Err(err) => tracing::debug!(%err, "could not warm the connection"),
    }
    Ok(())
}

fn deliver(submit: bool) -> Result<()> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .context("reading the transcript from stdin")?;
    let text = text.trim_end_matches('\n');
    if text.is_empty() {
        tracing::info!("nothing to deliver");
        return Ok(());
    }

    let client = Client::from_env().context("connecting to Herdr")?;
    let settings = Settings::load().context("reading the plugin config")?;
    let local_pane = match Context::from_env()?.target_pane() {
        Some(pane) => pane,
        None => client
            .focused_pane()
            .context("asking Herdr which pane is focused")?,
    };
    let latch = match sink::selected(&settings.remote)? {
        Some(latch) => latch,
        None => sink::Latch::local(Sink::Local(client), local_pane),
    };

    // A missing pane answers with pane_not_found rather than succeeding silently.
    let delivery = latch
        .sink
        .deliver(&latch.pane, text, submit)
        .with_context(|| format!("typing into {}", latch.pane))?;
    tracing::info!(
        pane = %latch.pane,
        at = latch.sink.describe(),
        chars = text.len(),
        ?delivery,
        "delivered"
    );
    Ok(())
}

fn record(out: &std::path::Path, seconds: u64) -> Result<()> {
    let silence = herdr_dictate::audio::SilenceConfig {
        max_duration: std::time::Duration::from_secs(seconds),
        ..Default::default()
    };
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let recording = capture::record(&capture::Source::Microphone, silence, stop, |_| {})
        .context("recording")?;
    capture::write_wav(out, &recording.samples).context("writing the wav")?;
    println!(
        "{:.1}s, {} samples, stopped by {:?} -> {}",
        recording.duration().as_secs_f64(),
        recording.samples.len(),
        recording.stopped_by,
        out.display()
    );
    Ok(())
}

fn fetch() -> Result<()> {
    let settings = Settings::load().context("reading the plugin config")?;
    let source = settings
        .engine
        .model
        .resolve(&model::cache_dir().context("locating the model cache")?)
        .context("resolving [engine.model]")?;
    let path = model::ensure(&source, &mut std::io::stderr()).context("fetching the model")?;
    println!("{}", path.display());
    Ok(())
}

fn transcribe(file: &std::path::Path) -> Result<()> {
    let samples = capture::read_wav(file).context("reading the wav")?;

    let settings = Settings::load().context("reading the plugin config")?;

    let started = std::time::Instant::now();
    let served = settings
        .server
        .enabled
        .then(|| server::try_transcribe(&samples))
        .flatten();
    let text = match served {
        Some(text) => {
            eprintln!("via the model server");
            text
        }
        None => {
            let mut engine = engine::build(&settings.engine, &mut std::io::stderr())
                .context("loading the engine")?;
            eprintln!("{}", engine.describe());
            engine.transcribe(&samples).context("transcribing")?
        }
    };
    eprintln!(
        "{:.1}s of audio in {:.1}s",
        samples.len() as f64 / 16000.0,
        started.elapsed().as_secs_f64()
    );
    println!("{text}");
    Ok(())
}

/// Exits non-zero when a check failed, so it is usable in a script.
fn run_doctor() -> ExitCode {
    let checks = doctor::run();
    let _ = doctor::render(&checks, &mut std::io::stdout());
    match doctor::worst(&checks) {
        doctor::Status::Fail => ExitCode::FAILURE,
        _ => ExitCode::SUCCESS,
    }
}
