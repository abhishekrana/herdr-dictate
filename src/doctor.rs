//! Diagnostics: one named check per thing that can break, each with a remedy.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::audio::{SilenceConfig, typical_level};
use crate::context::Context;
use crate::ipc::Client;
use crate::model::{self, Source};
use crate::settings::Settings;
use crate::{PLUGIN_ID, capture, config, link, live, server};

/// The entry to add to Herdr's own config. It names the command link, which
/// follows the plugin through updates; the binary's own path changes with each.
fn chip_remedy(link: &Path) -> String {
    let link = link.display();
    let config = config::config_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "~/.config/herdr/config.toml".into());
    format!(
        r#"add under [ui] in {config}: tab_bar_right = [{{ type = "command", command = "{link} status", interval_seconds = 1 }}]"#
    )
}

/// How long the level check listens for.
const LEVEL_SAMPLE: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    /// Works, but will probably misbehave.
    Warn,
    Fail,
}

#[derive(Debug)]
pub struct Check {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
    /// What to do about it. Empty when there is nothing to do.
    pub remedy: String,
}

fn ok(name: &'static str, detail: impl Into<String>) -> Check {
    Check {
        name,
        status: Status::Ok,
        detail: detail.into(),
        remedy: String::new(),
    }
}

fn warn(name: &'static str, detail: impl Into<String>, remedy: impl Into<String>) -> Check {
    Check {
        name,
        status: Status::Warn,
        detail: detail.into(),
        remedy: remedy.into(),
    }
}

fn fail(name: &'static str, detail: impl Into<String>, remedy: impl Into<String>) -> Check {
    Check {
        name,
        status: Status::Fail,
        detail: detail.into(),
        remedy: remedy.into(),
    }
}

/// Every check, in the order they are reported.
pub fn run() -> Vec<Check> {
    vec![
        herdr_socket(),
        focused_pane(),
        input_device(),
        input_level(),
        model_file(),
        engine_device(),
        model_server(),
        live_typing(),
        config_file(),
        bindings(),
        registration(),
        status_chip(),
        plugin_dirs(),
        remote_machine(),
        remote_ssh(),
        remote_herdr(),
        remote_session(),
        remote_control(),
    ]
}

/// Everything the remote checks need, fetched once.
///
/// One round trip answers three questions; asking separately would be three
/// connections and, worse, three different answers.
fn probe() -> &'static Option<RemoteState> {
    static PROBE: std::sync::OnceLock<Option<RemoteState>> = std::sync::OnceLock::new();
    PROBE.get_or_init(remote_state)
}

struct RemoteState {
    machine: crate::machine::Machine,
    latch: Option<crate::sink::Latch>,
    error: Option<String>,
}

fn remote_state() -> Option<RemoteState> {
    let config = Settings::load().unwrap_or_default().remote;
    if !config.enabled {
        return None;
    }
    let machine = crate::machine::selected(&crate::machine::herdr_bin(&config.herdr))
        .ok()
        .flatten()?;
    let (latch, error) = match crate::sink::selected(&config) {
        Ok(latch) => (latch, None),
        Err(err) => (None, Some(err.to_string())),
    };
    Some(RemoteState {
        machine,
        latch,
        error,
    })
}

/// Which machine a dictation would go to. Nothing selected is the ordinary
/// case, not a problem.
fn remote_machine() -> Check {
    let name = "remote.machine";
    let Some(state) = probe() else {
        return ok(name, "none selected; delivering locally");
    };
    if !state.machine.enabled {
        return fail(
            name,
            format!("{} is selected but disabled", state.machine.label),
            "herdr machine enable <id>, or select another machine",
        );
    }
    ok(
        name,
        format!("{} ({})", state.machine.label, state.machine.target),
    )
}

/// Non-interactive key auth, which is a precondition rather than a nicety.
fn remote_ssh() -> Check {
    let name = "remote.ssh";
    let Some(state) = probe() else {
        return ok(name, "no machine selected");
    };
    match &state.error {
        None => ok(name, format!("reaches {}", state.machine.target)),
        Some(err) => fail(
            name,
            err.clone(),
            format!(
                "ssh {} true must succeed without a prompt; host keys are checked \
                 strictly, so connect once by hand first, and load a passphrased \
                 key with ssh-add",
                state.machine.target
            ),
        ),
    }
}

/// Herdr commonly lives under the user's home, which a non-interactive shell
/// does not have on PATH.
fn remote_herdr() -> Check {
    let name = "remote.herdr";
    let Some(state) = probe() else {
        return ok(name, "no machine selected");
    };
    match state.latch.as_ref().map(|l| l.sink.describe_binary()) {
        Some(path) if !path.is_empty() => ok(name, path.to_string()),
        _ => warn(
            name,
            "not resolved",
            format!(
                "set [remote.machines.\"{}\"] herdr to its absolute path",
                state.machine.id
            ),
        ),
    }
}

/// The pane a dictation would land in, and whether an agent is living there.
fn remote_session() -> Check {
    let name = "remote.session";
    let Some(state) = probe() else {
        return ok(name, "no machine selected");
    };
    let Some(latch) = state.latch.as_ref() else {
        return fail(
            name,
            format!("session {} did not answer", state.machine.session),
            "start that session on the machine, or fix the profile's session name",
        );
    };
    let occupant = match latch.occupant {
        crate::remote::Occupant::Agent => "an agent",
        crate::remote::Occupant::Other => "a shell, so nothing will be submitted",
    };
    ok(name, format!("{} hosts {occupant}", latch.pane))
}

/// Sharing one ssh connection is what keeps a dictation off a fresh handshake.
fn remote_control() -> Check {
    let name = "remote.control";
    let Some(state) = probe() else {
        return ok(name, "no machine selected");
    };
    match crate::remote::control_path(&state.machine.target) {
        Some(path) => ok(name, path.display().to_string()),
        None => warn(
            name,
            "the socket path is too long to share a connection",
            "every call reconnects, costing about half a second each",
        ),
    }
}

/// Whether Herdr runs this binary, or another build of the plugin.
fn registration() -> Check {
    let name = "plugin.registration";
    let Ok(client) = Client::from_env() else {
        return warn(name, "not running inside Herdr", "expected outside Herdr");
    };
    let root = match client.plugin_root() {
        Ok(Some(root)) => root,
        Ok(None) => {
            return fail(
                name,
                "not registered",
                "herdr plugin link <dir>, or herdr plugin install abhishekrana/herdr-dictate",
            );
        }
        Err(err) => return warn(name, err.to_string(), "check the Herdr socket"),
    };
    // The binary sits at <root>/target/release/, so its root is three up.
    let mine = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.ancestors().nth(3).map(Path::to_path_buf));
    match mine {
        Some(mine) if mine == Path::new(&root) => ok(name, root),
        Some(mine) => fail(
            name,
            format!("Herdr runs {root}, this binary is from {}", mine.display()),
            "scripts/deploy.sh, or herdr plugin link the directory you build in",
        ),
        None => warn(name, format!("registered at {root}"), ""),
    }
}

/// The tab-bar chip, which the user adds to Herdr's own config.
fn status_chip() -> Check {
    let name = "status.chip";
    let link = link::path().unwrap_or_default();
    let Ok(path) = config::config_path() else {
        return warn(name, "no Herdr config path", "set HOME");
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return warn(
            name,
            format!("{} is unreadable", path.display()),
            chip_remedy(&link),
        );
    };
    chip_check(&text, &link, Path::exists)
}

/// Judges the chip's command in Herdr's config `text`. A path inside Herdr's
/// plugin directory names one installed version, which the next update removes;
/// `exists` is the filesystem, passed in so this stays testable.
fn chip_check(text: &str, link: &Path, exists: impl Fn(&Path) -> bool) -> Check {
    let name = "status.chip";
    let Some(binary) = chip_binary(text) else {
        return warn(name, "not in tab_bar_right", chip_remedy(link));
    };
    let binary = Path::new(binary);
    if binary == link {
        ok(
            name,
            "configured in tab_bar_right, through the command link",
        )
    } else if !exists(binary) {
        warn(
            name,
            format!("the chip runs {}, which does not exist", binary.display()),
            chip_remedy(link),
        )
    } else if binary.to_string_lossy().contains("/herdr/plugins/") {
        warn(
            name,
            format!(
                "the chip runs {}, which the next update removes",
                binary.display()
            ),
            chip_remedy(link),
        )
    } else {
        ok(
            name,
            format!("configured in tab_bar_right, running {}", binary.display()),
        )
    }
}

/// The binary in a `"<binary> status"` command, read back to the quote or space
/// before it.
fn chip_binary(text: &str) -> Option<&str> {
    const COMMAND: &str = "herdr-dictate status";
    let at = text.find(COMMAND)? + COMMAND.len() - " status".len();
    let start = text[..at]
        .rfind(|c: char| c == '"' || c == '\'' || c.is_whitespace())
        .map_or(0, |i| i + 1);
    Some(&text[start..at])
}

/// The most severe status present.
pub fn worst(checks: &[Check]) -> Status {
    if checks.iter().any(|c| c.status == Status::Fail) {
        Status::Fail
    } else if checks.iter().any(|c| c.status == Status::Warn) {
        Status::Warn
    } else {
        Status::Ok
    }
}

pub fn render(checks: &[Check], out: &mut impl Write) -> std::io::Result<()> {
    writeln!(
        out,
        "herdr-dictate {} ({PLUGIN_ID})",
        env!("CARGO_PKG_VERSION")
    )?;
    let width = checks.iter().map(|c| c.name.len()).max().unwrap_or(0);
    for check in checks {
        let status = match check.status {
            Status::Ok => "ok  ",
            Status::Warn => "warn",
            Status::Fail => "FAIL",
        };
        writeln!(out, "{status}  {:width$}  {}", check.name, check.detail)?;
        if !check.remedy.is_empty() {
            writeln!(out, "      {:width$}  -> {}", "", check.remedy)?;
        }
    }
    Ok(())
}

fn herdr_socket() -> Check {
    match Client::from_env() {
        Ok(client) => match client.focused_pane() {
            Ok(_) => ok("herdr.socket", client.socket_path().display().to_string()),
            Err(err) => fail(
                "herdr.socket",
                err.to_string(),
                "Is the server running? Try `herdr status`.",
            ),
        },
        Err(err) => warn(
            "herdr.socket",
            err.to_string(),
            "Expected outside Herdr; delivery needs a running server.",
        ),
    }
}

fn focused_pane() -> Check {
    match Context::from_env().ok().and_then(|c| c.target_pane()) {
        Some(pane) => ok(
            "herdr.pane",
            format!("{pane} (from the invocation context)"),
        ),
        None => match Client::from_env().and_then(|c| c.focused_pane()) {
            Ok(pane) => ok("herdr.pane", format!("{pane} (asked the server)")),
            // Outside Herdr there is no pane to find, which is not a fault.
            Err(crate::Error::NotInHerdr) => {
                warn("herdr.pane", "no Herdr session", "Expected outside Herdr.")
            }
            Err(err) => fail(
                "herdr.pane",
                err.to_string(),
                "Focus a Herdr pane, or run this from inside one.",
            ),
        },
    }
}

fn input_device() -> Check {
    match capture::describe_input() {
        Ok(detail) => ok("audio.device", detail),
        Err(err) => fail(
            "audio.device",
            err.to_string(),
            "Check the microphone is connected and not muted.",
        ),
    }
}

/// Measure the room against the speech threshold.
///
/// Ambient level at or above it means trailing-silence auto-stop never fires.
fn input_level() -> Check {
    let threshold = SilenceConfig::default().threshold;
    let silence = SilenceConfig {
        max_duration: LEVEL_SAMPLE,
        ..SilenceConfig::default()
    };
    match capture::record(
        &capture::Source::Microphone,
        silence,
        Arc::new(AtomicBool::new(false)),
        |_| {},
    ) {
        Err(err) => fail(
            "audio.level",
            err.to_string(),
            "The device opened but did not record.",
        ),
        Ok(recording) if recording.samples.is_empty() => fail(
            "audio.level",
            "no samples captured",
            "The stream opened but delivered nothing.",
        ),
        Ok(recording) => {
            let ambient = typical_level(&recording.samples);
            let detail = format!("ambient rms {ambient:.0}, speech threshold {threshold:.0}");
            if ambient >= threshold {
                warn(
                    "audio.level",
                    detail,
                    "Room tone counts as speech, so auto-stop may not fire. Raise the threshold.",
                )
            } else {
                ok("audio.level", detail)
            }
        }
    }
}

/// Whether the configured model is on disk. Absent is a warning: the first
/// dictation downloads it, and only waits longer for it.
fn model_file() -> Check {
    let settings = match Settings::load() {
        Ok(settings) => settings,
        Err(err) => {
            return fail(
                "model.file",
                err.to_string(),
                "Fix the plugin's config.toml.",
            );
        }
    };
    model_file_check(model::cache_dir().and_then(|dir| settings.engine.model.resolve(&dir)))
}

fn model_file_check(source: crate::Result<Source>) -> Check {
    let name = "model.file";
    match source {
        Err(err) => fail(
            name,
            err.to_string(),
            "Fix [engine.model] in the plugin's config.toml.",
        ),
        Ok(Source::Local(path)) if path.exists() => ok(name, path.display().to_string()),
        Ok(Source::Local(path)) => fail(
            name,
            format!("{} does not exist", path.display()),
            "Point [engine.model] path at a model file.",
        ),
        Ok(Source::Download { cached_as, .. }) if cached_as.exists() => {
            ok(name, cached_as.display().to_string())
        }
        Ok(Source::Download { url, .. }) => warn(
            name,
            format!("not downloaded yet ({url})"),
            "Run `herdr-dictate fetch`, or the first dictation downloads it.",
        ),
    }
}

/// The vendors of the GPUs the kernel sees, by PCI vendor id, whether or not a
/// driver lets anything compute on them.
fn gpus_present() -> Vec<&'static str> {
    let mut vendors: Vec<&'static str> = std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path().join("device/vendor")).ok())
        .filter_map(|id| gpu_vendor(id.trim()))
        .collect();
    vendors.sort_unstable();
    vendors.dedup();
    vendors
}

fn gpu_vendor(pci_id: &str) -> Option<&'static str> {
    match pci_id {
        "0x1002" => Some("AMD"),
        "0x8086" => Some("Intel"),
        "0x10de" => Some("NVIDIA"),
        _ => None,
    }
}

/// Where the model runs. The GPU is several times faster than the CPU, so a GPU
/// the machine has but the model cannot use is a warning, with the fix.
fn engine_device() -> Check {
    let gpus: Vec<String> = transcribe_cpp::devices()
        .into_iter()
        .filter(|d| {
            matches!(
                d.device_type,
                transcribe_cpp::DeviceType::Gpu | transcribe_cpp::DeviceType::Igpu
            )
        })
        .map(|d| d.description)
        .collect();
    device_check(
        &gpus,
        &gpus_present(),
        cfg!(any(
            feature = "vulkan",
            feature = "cuda",
            feature = "rocm",
            feature = "metal"
        )),
    )
}

fn device_check(usable: &[String], present: &[&str], gpu_build: bool) -> Check {
    let name = "engine.device";
    if let Some(first) = usable.first() {
        return ok(name, format!("GPU: {first}"));
    }
    let Some(vendor) = present.first() else {
        return ok(name, "CPU: no GPU found");
    };
    if !gpu_build {
        return warn(
            name,
            format!("CPU: this build has no GPU support, and the {vendor} GPU sits unused"),
            "Install the Vulkan build dependencies (scripts/install-deps.sh on Debian and Ubuntu), then \
             reinstall the plugin.",
        );
    }
    let driver = if *vendor == "NVIDIA" {
        "the NVIDIA driver"
    } else {
        "Mesa's Vulkan driver (mesa-vulkan-drivers on Debian and Ubuntu)"
    };
    warn(
        name,
        format!("CPU: no Vulkan driver for the {vendor} GPU"),
        format!("Install {driver}, then run `herdr-dictate serve-stop`."),
    )
}

/// Whether the model is resident. Absent only means the next dictation pays
/// the load itself.
fn model_server() -> Check {
    let path = server::socket_path();
    if server::is_running() {
        ok("model.server", format!("resident at {}", path.display()))
    } else {
        warn(
            "model.server",
            "not running",
            "The next dictation starts it.",
        )
    }
}

/// Whether words are typed at each pause or once the dictation ends.
fn live_typing() -> Check {
    let name = "typing.live";
    let settings = Settings::load().unwrap_or_default();
    let on = live::enabled(settings.chunking.enabled);
    let from = if live::overridden() {
        "set by toggle-chunking"
    } else {
        "from the config"
    };
    match (on, settings.server.enabled) {
        (true, false) => warn(
            name,
            format!("on ({from}), but the model server is off"),
            "Live typing needs [server] enabled; until then words arrive when you stop.",
        ),
        (true, true) => ok(name, format!("on: typed at each pause ({from})")),
        (false, _) => ok(name, format!("off: typed when you stop ({from})")),
    }
}

fn config_file() -> Check {
    let path = match config::config_path() {
        Ok(path) => path,
        Err(err) => return fail("config.file", err.to_string(), "Set HERDR_CONFIG_PATH."),
    };
    match std::fs::read_to_string(&path) {
        Err(_) => warn(
            "config.file",
            format!("{} (absent)", path.display()),
            "Run `herdr-dictate setup`.",
        ),
        Ok(text) if !config::is_parseable(&text) => fail(
            "config.file",
            format!("{} is not valid TOML", path.display()),
            "Run `herdr config check`.",
        ),
        Ok(_) => ok("config.file", path.display().to_string()),
    }
}

fn bindings() -> Check {
    let text = config::config_path()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let missing = config::missing_bindings(&text);
    if missing.is_empty() {
        ok("config.bindings", "all bound")
    } else {
        let names: Vec<&str> = missing.iter().map(|b| b.action).collect();
        warn(
            "config.bindings",
            format!("unbound: {}", names.join(", ")),
            "Run `herdr-dictate setup`.",
        )
    }
}

fn plugin_dirs() -> Check {
    match std::env::var_os("HERDR_PLUGIN_STATE_DIR") {
        None => warn(
            "plugin.dirs",
            "HERDR_PLUGIN_STATE_DIR unset",
            "Set when Herdr runs the plugin; expected outside it.",
        ),
        Some(dir) => {
            let dir = Path::new(&dir);
            if writable(dir) {
                ok("plugin.dirs", dir.display().to_string())
            } else {
                fail(
                    "plugin.dirs",
                    format!("{} is not writable", dir.display()),
                    "Check its ownership.",
                )
            }
        }
    }
}

fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".doctor-write-probe");
    let wrote = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    wrote
}

#[cfg(test)]
mod tests {
    use super::*;

    fn download(cached_as: &Path) -> crate::Result<Source> {
        Ok(Source::Download {
            url: "https://example.com/m.gguf".into(),
            sha256: "00".into(),
            cached_as: cached_as.to_path_buf(),
        })
    }

    fn chip(command: &str) -> String {
        format!(
            "[ui]\ntab_bar_right = [\n  {{ type = \"command\", command = \"{command}\", interval_seconds = 1 }},\n]\n"
        )
    }

    #[test]
    fn a_chip_through_the_link_passes() {
        let link = Path::new("/s/herdr/plugins/abhishekrana.dictate/herdr-dictate");
        let text = chip("/s/herdr/plugins/abhishekrana.dictate/herdr-dictate status");
        assert_eq!(chip_check(&text, link, |_| true).status, Status::Ok);
    }

    #[test]
    fn a_chip_on_one_installed_version_warns_that_an_update_breaks_it() {
        let link = Path::new("/s/link/herdr-dictate");
        let text = chip(
            "/c/herdr/plugins/github-installations/x/1-0/checkout/target/release/herdr-dictate status",
        );
        let check = chip_check(&text, link, |_| true);
        assert_eq!(check.status, Status::Warn);
        assert!(check.detail.contains("next update"));
        assert!(check.remedy.contains("/s/link/herdr-dictate status"));
    }

    #[test]
    fn a_chip_on_a_missing_binary_warns() {
        let text = chip("/gone/herdr-dictate status");
        let check = chip_check(&text, Path::new("/s/link/herdr-dictate"), |_| false);
        assert_eq!(check.status, Status::Warn);
        assert!(check.detail.contains("does not exist"));
    }

    #[test]
    fn a_chip_on_a_build_of_ones_own_passes() {
        let text = chip("/home/u/src/herdr-dictate/target/release/herdr-dictate status");
        assert_eq!(
            chip_check(&text, Path::new("/s/link/herdr-dictate"), |_| true).status,
            Status::Ok
        );
    }

    #[test]
    fn no_chip_warns() {
        assert_eq!(
            chip_check("[ui]\n", Path::new("/s/l"), |_| true).status,
            Status::Warn
        );
    }

    #[test]
    fn a_usable_gpu_is_named() {
        let check = device_check(&["AMD Radeon 860M".into()], &["AMD"], true);
        assert_eq!(check.status, Status::Ok);
        assert!(check.detail.contains("AMD Radeon 860M"));
    }

    #[test]
    fn no_gpu_at_all_is_fine_on_the_cpu() {
        assert_eq!(device_check(&[], &[], true).status, Status::Ok);
    }

    #[test]
    fn a_gpu_without_a_driver_names_the_driver() {
        let check = device_check(&[], &["AMD"], true);
        assert_eq!(check.status, Status::Warn);
        assert!(check.remedy.contains("mesa-vulkan-drivers"));
        let check = device_check(&[], &["NVIDIA"], true);
        assert!(check.remedy.contains("NVIDIA driver"));
    }

    #[test]
    fn a_cpu_only_build_on_a_gpu_machine_says_to_rebuild() {
        let check = device_check(&[], &["Intel"], false);
        assert_eq!(check.status, Status::Warn);
        assert!(check.remedy.contains("reinstall"));
    }

    #[test]
    fn only_display_vendors_count_as_gpus() {
        assert_eq!(gpu_vendor("0x1002"), Some("AMD"));
        assert_eq!(gpu_vendor("0x1af4"), None);
    }

    #[test]
    fn a_model_not_yet_downloaded_warns_and_names_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let check = model_file_check(download(&dir.path().join("m.gguf")));
        assert_eq!(check.status, Status::Warn);
        assert!(check.remedy.contains("herdr-dictate fetch"));
    }

    #[test]
    fn a_downloaded_model_passes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("m.gguf");
        std::fs::write(&file, b"").unwrap();
        assert_eq!(model_file_check(download(&file)).status, Status::Ok);
    }

    #[test]
    fn a_missing_local_model_fails() {
        let dir = tempfile::tempdir().unwrap();
        let check = model_file_check(Ok(Source::Local(dir.path().join("absent.gguf"))));
        assert_eq!(check.status, Status::Fail);
    }

    #[test]
    fn the_worst_status_wins() {
        assert_eq!(worst(&[]), Status::Ok);
        assert_eq!(worst(&[ok("a", "")]), Status::Ok);
        assert_eq!(worst(&[ok("a", ""), warn("b", "", "r")]), Status::Warn);
        assert_eq!(
            worst(&[warn("a", "", "r"), fail("b", "", "r")]),
            Status::Fail
        );
    }

    #[test]
    fn rendering_names_every_check_and_its_remedy() {
        let mut out = Vec::new();
        render(
            &[ok("a.one", "fine"), fail("b.two", "broken", "fix it")],
            &mut out,
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("a.one"));
        assert!(text.contains("FAIL"));
        assert!(text.contains("-> fix it"));
    }

    #[test]
    fn a_passing_check_prints_no_remedy_arrow() {
        let mut out = Vec::new();
        render(&[ok("a.one", "fine")], &mut out).unwrap();
        assert!(!String::from_utf8(out).unwrap().contains("->"));
    }
}
