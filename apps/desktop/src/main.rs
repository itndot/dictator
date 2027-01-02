#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Dictator for Windows and Linux: tray + global hotkey + microphone + pill overlay + paste, on top of dictator-core.
mod audio;
mod autostart;
mod decode;
mod dialog;
mod filejob;
mod hotkey;
mod i18n;
mod install;
mod ipc;
mod learn;
mod logging;
mod models;
mod overlay;
mod paste;
mod platform;
#[cfg(target_os = "linux")]
mod portal;
mod report;
mod settings;
mod sound;
mod tokens;
mod tray;
mod update;

use dictator_core::engine::Engine;
use dictator_core::machine::{Command, ErrorCode, Event, Machine, OverlayKind, Sound, State};
use dictator_core::registry;
use overlay::{Glyph, Overlay, Visual};
use paste::{ClipWorker, InsertResult, Job};
use settings::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray::{Item, Tray};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

/// CI sets BETA_VERSION (e.g. 0.4.2-beta.14) so the About box matches the package name.
pub const VERSION: &str = match option_env!("BETA_VERSION") { Some(v) => v, None => env!("CARGO_PKG_VERSION") };

#[derive(Debug)]
enum Ev {
    Hotkey,
    Menu(String),
    Recognized(Result<String, String>, f64),
    Loaded(Result<f64, String>),
    DlProgress(u8),
    DlDone(String, Result<(), String>),
    Inserted(InsertResult),
    DeviceChanged,
    PortalReady(bool),
    /// The "choose a file" dialog closed (None: cancelled or unavailable).
    FilePicked(Result<Option<PathBuf>, String>),
    File(FileMsg),
    Update(UpdateMsg),
    Quit,
}

#[derive(Debug)]
enum FileMsg {
    Note(filejob::Note),
    /// Result of the job and, if there was a transcript, where it was saved.
    Done(Result<Option<filejob::Finished>, filejob::Failure>, Option<Result<PathBuf, String>>),
}

#[derive(Debug)]
enum UpdateMsg {
    Checked { manual: bool, result: Result<update::Checked, String> },
    Progress(u8),
    Downloaded(Result<(), String>),
}

/// A file transcription in progress.
struct FileRun {
    cancel: Arc<AtomicBool>,
    duration: Option<f64>,
    pct: Option<u8>,
    stage: filejob::Stage,
    lang: Option<(String, filejob::LangSource)>,
    name: String,
    cancelling: bool,
}

enum Upd {
    Idle,
    Checking,
    Available(update::Info),
    Downloading(u8),
    /// The AppImage was replaced; restart to run the new version.
    Restart,
    /// A verified .deb is in Downloads.
    DebReady(PathBuf),
}

#[derive(Default, Clone)]
struct Args {
    input_file: Option<String>,
    no_hotkey: bool,
    no_tray: bool,
    auto_dictate: bool,
    exit_after: bool,
    insert_stdout: bool,
    no_sound: bool,
    stderr_log: bool,
    lang: Option<String>,
    models_dir: Option<String>,
    hold_ms: u64,
    toggle: bool,
    multi: bool,
    transcribe: Option<String>,
    format: Option<String>,
    out: Option<String>,
    timestamps: bool,
    check_update: bool,
    /// Test option: start a file job at launch (as if the file had been chosen in the dialog).
    open_file: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { hold_ms: 1200, ..Default::default() };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        match k.as_str() {
            "--input-file" => a.input_file = it.next(),
            "--no-hotkey" => a.no_hotkey = true,
            "--no-tray" => a.no_tray = true,
            "--auto-dictate" => a.auto_dictate = true,
            "--exit-after" => a.exit_after = true,
            "--insert" => a.insert_stdout = it.next().as_deref() == Some("stdout"),
            "--no-sound" => a.no_sound = true,
            "--stderr-log" => a.stderr_log = true,
            "--lang" => a.lang = it.next(),
            "--models-dir" => a.models_dir = it.next(),
            "--hold-ms" => a.hold_ms = it.next().and_then(|v| v.parse().ok()).unwrap_or(1200),
            "--toggle" => a.toggle = true,
            "--press-paste" => { std::thread::sleep(Duration::from_millis(500)); let r = platform::send_paste(false); log::info!("dictator: press-paste result {r:?}"); std::process::exit(if r.is_ok() { 0 } else { 1 }); }
            "--allow-multiple" => a.multi = true,
            "--transcribe" => a.transcribe = it.next(),
            "--format" => a.format = it.next(),
            "--out" => a.out = it.next(),
            "--timestamps" => a.timestamps = true,
            "--check-update" => a.check_update = true,
            "--open-file" => a.open_file = it.next(),
            "--verify-manifest" => {
                // release check (scripts/release-desktop.sh): no window, no network
                let (m, d) = (it.next().unwrap_or_default(), it.next().unwrap_or_default());
                match update::verify_manifest_dir(&update::Policy::production(), std::path::Path::new(&m), std::path::Path::new(&d)) {
                    Ok(lines) => { for l in lines { println!("{l}"); } std::process::exit(0); }
                    Err(e) => { eprintln!("verify: {e}"); std::process::exit(1); }
                }
            }
            "--version" | "-V" => { println!("Dictator {VERSION}"); std::process::exit(0); }
            "--help" | "-h" => {
                println!("Dictator {VERSION} — local push-to-talk dictation\n\n  dictator              run in the tray\n  dictator --toggle     start/stop dictation in the running instance (for Wayland shortcuts)\n  dictator --transcribe FILE [--format txt|md|srt|vtt|json] [--lang auto|CODE] [--out PATH|-] [--timestamps]\n                        transcribe an audio/video file (progress on stderr; the saved path on stdout; exit 0 ok, 1 error, 2 usage, 3 no speech)\n  dictator --check-update   check for a newer version and print the result (nothing is installed)\n\nTest options: --input-file F.f32 --no-hotkey --no-tray --auto-dictate --insert stdout --exit-after --lang L --models-dir D --hold-ms N --allow-multiple --stderr-log");
                std::process::exit(0);
            }
            other => eprintln!("unknown option {other}"),
        }
    }
    a
}

struct App {
    proxy: EventLoopProxy<Ev>,
    args: Args,
    cfg: Settings,
    machine: Machine,
    engine: Arc<Mutex<Engine>>,
    loaded: bool,
    load_secs: f64,
    rec: Option<audio::Recording>,
    overlay: Option<Overlay>,
    overlay_next: Option<Instant>,
    learn: Option<learn::Learn>,
    tray: Option<Tray>,
    hk: Option<hotkey::Hotkeys>,
    clip: ClipWorker,
    focus0: u64,
    note_copy_only: bool,
    downloading: Option<u8>,
    idle_until: Option<Instant>,
    quit_at: Option<Instant>,
    auto_stop_at: Option<Instant>,
    auto_started: bool,
    started: bool,
    session: platform::Session,
    hotkey_ok: bool,
    /// Never loaded: only answers "which models are on disk" without taking the engine lock (a file job holds it).
    probe: Engine,
    picking: bool,
    file: Option<FileRun>,
    last_result: Option<PathBuf>,
    upd: Upd,
    kind: install::Kind,
    update_check_at: Option<Instant>,
    pending_update: Option<(PathBuf, update::Asset)>,
    checking: bool,
}

/// Saves the transcript next to the source file (or in Documents).
fn save_result(spec: &filejob::Spec, text: &str) -> Result<PathBuf, String> {
    filejob::save_next_to(&spec.path, spec.format.extension(), text).map_err(|e| e.to_string())
}

fn make_engine(models_dir: Option<String>) -> Engine {
    let mut eng = Engine::new(models_dir.map(Into::into).unwrap_or_else(settings::models_dir));
    for d in settings::bundled_model_dirs() { eng.add_dir(d); }
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    eng.set_threads(if n <= 2 { n } else { (n / 2).min(8) });
    eng
}

fn now_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

fn lang_name(code: &str) -> String {
    registry::find(code).map(|l| if i18n::is_ru() { l.name_ru } else { l.name_en }.to_string()).unwrap_or_else(|| code.to_string())
}

impl App {
    fn new(proxy: EventLoopProxy<Ev>, args: Args, cfg: Settings) -> App {
        let eng = make_engine(args.models_dir.clone());
        let probe = make_engine(args.models_dir.clone());
        App {
            proxy, args, cfg, machine: Machine::new(), engine: Arc::new(Mutex::new(eng)), loaded: false, load_secs: 0.0, rec: None,
            overlay: None, overlay_next: None, learn: None, tray: None, hk: None, clip: ClipWorker::new(), focus0: 0, note_copy_only: false,
            downloading: None, idle_until: None, quit_at: None, auto_stop_at: None, auto_started: false, started: false,
            session: platform::session(), hotkey_ok: false,
            probe, picking: false, file: None, last_result: None, upd: Upd::Idle, kind: install::detect(), update_check_at: None, pending_update: None, checking: false,
        }
    }

    // ───────── model ─────────
    fn lang(&self) -> String { self.args.lang.clone().unwrap_or_else(|| self.cfg.lang.clone()) }

    fn has_model(&self, lang: &str) -> bool { self.probe.has_model(lang) }

    fn preload(&mut self) {
        let lang = self.lang();
        if !self.has_model(&lang) { return; }
        self.machine.model_loading = true;
        let (eng, px) = (self.engine.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            let r = eng.lock().map_err(|e| e.to_string()).and_then(|mut e| e.load(&lang));
            let _ = px.send_event(Ev::Loaded(r));
        });
    }

    fn start_download(&mut self, lang: String) {
        if self.downloading.is_some() { return; }
        log::info!("dictator: downloading model for {lang}");
        self.downloading = Some(0);
        self.machine.model_loading = true;
        let (dir, px) = (self.args.models_dir.clone().map(Into::into).unwrap_or_else(settings::models_dir), self.proxy.clone());
        std::thread::spawn(move || {
            let mut last = 255u8;
            let r = models::download(&lang, &dir, |p| if p != last { last = p; let _ = px.send_event(Ev::DlProgress(p)); });
            let _ = px.send_event(Ev::DlDone(lang, r));
        });
        self.show_status(Visual::Status(Glyph::Download, tokens::color("accent.info")), i18n::t("downloading"), Some(0), None);
    }

    fn select_language(&mut self, code: String) {
        if code == self.cfg.lang { return; }
        if self.has_model(&code) { self.apply_language(code); } else { self.start_download(code); }
    }

    fn apply_language(&mut self, code: String) {
        self.cfg.lang = code;
        self.cfg.save();
        self.args.lang = None;
        self.loaded = false;
        if self.file.is_none() { if let Ok(mut e) = self.engine.lock() { e.unload(); } }
        self.preload();
        self.refresh_tray();
    }

    // ───────── overlay ─────────
    fn show_status(&mut self, v: Visual, text: &str, progress: Option<u8>, hold: Option<Duration>) {
        let el = unsafe_el();
        match (&mut self.overlay, el) {
            (Some(o), _) => o.set(v, text, progress, hold),
            (None, Some(el)) => { self.overlay = Overlay::open(el, v, text, progress, hold); }
            _ => {}
        }
        self.overlay_next = Some(Instant::now());
    }

    fn apply_overlay(&mut self, kind: OverlayKind, code: ErrorCode) {
        let ok = tokens::color("accent.success");
        let hold = |p: &str| Some(tokens::ms(p));
        let (v, text, hold): (Visual, String, Option<Duration>) = match kind {
            OverlayKind::Recording => (Visual::Recording, String::new(), None),
            OverlayKind::Processing => (Visual::Processing, i18n::t("processing").into(), None),
            OverlayKind::Success => (Visual::Status(Glyph::Check, ok), i18n::t("success").into(), hold("hold.successMs")),
            OverlayKind::FocusChanged => {
                let t = if std::mem::take(&mut self.note_copy_only) { i18n::t("copiedOnly") } else { i18n::t("focusChanged") };
                (Visual::Status(Glyph::Clipboard, tokens::color("accent.warning")), t.into(), hold("hold.focusMs"))
            }
            OverlayKind::SecureField => (Visual::Status(Glyph::Clipboard, tokens::color("accent.warning")), i18n::t("secureField").into(), hold("hold.focusMs")),
            OverlayKind::Error => {
                let t = match code { ErrorCode::MicDenied => "errMic", ErrorCode::AccessDenied => "errAccess", ErrorCode::NoSpeech => "errNoSpeech", ErrorCode::Generic => "errGeneric" };
                (Visual::Status(Glyph::Warning, tokens::color("accent.error")), i18n::t(t).into(), hold("hold.errorMs"))
            }
            OverlayKind::Loading => (Visual::Status(Glyph::Download, tokens::color("accent.info")), i18n::t("loading").into(), hold("hold.loadingMs")),
            OverlayKind::Cancelled => (Visual::Status(Glyph::Cross, tokens::color("accent.muted")), i18n::t("cancelled").into(), hold("hold.cancelMs")),
        };
        self.show_status(v, &text, None, hold);
    }

    // ───────── machine ─────────
    fn dispatch(&mut self, e: Event) {
        let was = self.machine.state();
        let cmds = self.machine.handle(e);
        for c in cmds { self.exec(c); }
        let now = self.machine.state();
        if was != now { log::info!("dictator: state {was:?} -> {now:?}"); self.on_state(now); }
    }

    fn on_state(&mut self, s: State) {
        self.idle_until = None;
        if s == State::Idle && self.loaded { self.idle_until = Some(Instant::now() + tokens::ms("limits.unloadAfterIdleSeconds") * 1000); }
        self.refresh_tray();
        if s == State::Idle && self.args.input_file.is_none() && self.file.is_none() { self.maybe_check_updates(); }
        if s == State::Idle && self.args.exit_after && self.auto_started && self.quit_at.is_none() {
            self.quit_at = Some(Instant::now() + Duration::from_millis(self.args.hold_ms + 600));
        }
    }

    fn exec(&mut self, c: Command) {
        match c {
            Command::PlaySound(s) => {
                if self.cfg.sounds && !self.args.insert_stdout && !self.args.no_sound { sound::play(s); if s == Sound::Start { std::thread::sleep(tokens::ms("limits.startSoundDelayMs")); } }
            }
            Command::StartAudio => {
                self.focus0 = platform::focus_id();
                let r = if let Some(f) = &self.args.input_file {
                    audio::read_f32_file(std::path::Path::new(f)).map(|p| audio::Recording::from_pcm(&p)).map_err(audio::StartError::Other)
                } else {
                    let px = self.proxy.clone();
                    audio::Recording::start_mic(move || { let _ = px.send_event(Ev::DeviceChanged); })
                };
                match r {
                    Ok(rec) => { self.rec = Some(rec); self.dispatch(Event::AudioStarted); }
                    Err(e) => {
                        log::warn!("dictator: cannot start audio: {e:?}");
                        let code = match e { audio::StartError::Denied => ErrorCode::MicDenied, _ => ErrorCode::Generic };
                        self.dispatch(Event::AudioFailed(code));
                    }
                }
            }
            Command::StopAudio => {
                let pcm = self.rec.take().map(|r| r.finish()).unwrap_or_default();
                let (eng, px, lang) = (self.engine.clone(), self.proxy.clone(), self.lang());
                std::thread::spawn(move || {
                    let t0 = Instant::now();
                    let secs = pcm.len() as f64 / 16000.0;
                    let r = eng.lock().map_err(|e| e.to_string()).and_then(|mut e| e.transcribe(&lang, &pcm));
                    log::info!("dictator: recognised {:.1}s of audio in {:.2}s ({})", secs, t0.elapsed().as_secs_f64(), if r.is_ok() { "ok" } else { "error" });
                    let _ = px.send_event(Ev::Recognized(r, t0.elapsed().as_secs_f64()));
                });
            }
            Command::ShowOverlay(k, code) => self.apply_overlay(k, code),
            Command::HideOverlay => { if let Some(o) = &mut self.overlay { o.begin_close(); self.overlay_next = Some(Instant::now()); } }
            Command::InsertText(t) => {
                let text = if self.cfg.space_after { format!("{t} ") } else { t };
                if self.args.insert_stdout {
                    println!("DICTATED: {}", text.trim_end());
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    self.dispatch(Event::Inserted);
                    return;
                }
                let now = platform::focus_id();
                log::info!("dictator: inserting {} chars (focus {} -> {})", text.chars().count(), self.focus0, now);
                if self.focus0 != 0 && now != 0 && now != self.focus0 { self.dispatch(Event::FocusChanged); self.clip.send(Job::Copy(text)); return; }
                let px = self.proxy.clone();
                self.clip.send(Job::Insert { text, terminal: platform::focus_is_terminal(), reply: Box::new(move |r| { let _ = px.send_event(Ev::Inserted(r)); }) });
            }
            Command::CopyText(t) => { if !self.args.insert_stdout { self.clip.send(Job::Copy(t)); } }
        }
    }

    fn on_hotkey(&mut self) {
        if self.file.is_some() && self.machine.state() == State::Idle {
            // dictation and file jobs share one engine: the key refuses while a file is being transcribed
            self.notice(Glyph::Clipboard, "accent.warning", i18n::t("tfBusyDictation"));
            return;
        }
        if self.machine.state() == State::Idle && !self.machine.model_loading {
            let lang = self.lang();
            if !self.has_model(&lang) { self.start_download(lang); return; }
            if !self.loaded { self.preload(); }
        }
        self.dispatch(Event::Hotkey);
    }

    // ───────── tray ─────────
    fn menu(&self) -> Vec<Item> {
        use i18n::t;
        let mut m = vec![];
        let busy_file = self.file.is_some();
        let label = match self.machine.state() {
            State::Idle if busy_file => Item::disabled(t("tfBusyDictation")),
            State::Idle if self.machine.model_loading => Item::disabled(t("menuLoading")),
            State::Idle => Item::action("toggle", t("menuStart")),
            State::Recording => Item::action("toggle", t("menuStop")),
            _ => Item::disabled(t("menuBusy")),
        };
        m.push(label);
        match &self.file {
            Some(f) => {
                let pct = f.pct.map(|p| format!(" ({p}%)")).unwrap_or_default();
                m.push(Item::action("file-cancel", format!("{}{}", t("menuCancelFile"), if f.cancelling { String::new() } else { pct })));
            }
            None => m.push(Item::action("file", t("menuTranscribe"))),
        }
        if let Some(p) = &self.last_result { if p.exists() { m.push(Item::action("last-result", t("menuLastResult"))); } }
        if let Some(u) = self.update_items() { m.push(u); }
        m.push(Item::Sep);
        m.push(self.recents_menu());
        m.push(self.settings_menu());
        m.push(Item::Sep);
        match &self.upd {
            Upd::Checking => m.push(Item::disabled(t("updChecking"))),
            _ => m.push(Item::action("upd-check", t("menuUpdates"))),
        }
        m.push(Item::action("about", t("menuAbout")));
        m.push(Item::Sep);
        m.push(Item::action("quit", t("menuQuit")));
        m
    }

    fn recents_menu(&self) -> Item {
        use i18n::t;
        let mut recents: Vec<Item> = self.machine.recents().iter().enumerate().map(|(i, r)| {
            let one: String = r.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = if one.chars().count() > 56 { one.chars().take(56).collect::<String>() + "…" } else { one };
            Item::action(format!("recent:{i}"), short)
        }).collect();
        if recents.is_empty() { recents.push(Item::disabled(t("menuEmpty"))); } else { recents.push(Item::Sep); recents.push(Item::action("clear", t("menuClear"))); }
        Item::Sub { label: t("menuRecents").into(), items: recents }
    }

    /// The "update available" entry (or the state of an update in progress), if any.
    fn update_items(&self) -> Option<Item> {
        use i18n::{fmt, t};
        match &self.upd {
            Upd::Available(i) => {
                let can_install = i.asset.is_some() && self.kind != install::Kind::Other && self.kind != install::Kind::WindowsPortable;
                let install_label = match self.kind {
                    install::Kind::WindowsInstalled => t("updInstallRestart"),
                    install::Kind::Deb => t("updDownloadDeb"),
                    _ => t("updInstall"),
                };
                let mut v = vec![];
                if can_install { v.push(Item::action("upd-install", install_label)); }
                v.push(Item::action("upd-notes", t("updWhatsNew")));
                v.push(Item::Sep);
                v.push(Item::action("upd-skip", t("updSkip")));
                v.push(Item::action("upd-later", t("updLater")));
                Some(Item::Sub { label: fmt("updAvailable", &[("v", &i.version)]), items: v })
            }
            Upd::Downloading(p) => Some(Item::disabled(format!("{} {p}%", t("updDownloading").trim_end_matches('…')))),
            Upd::Restart => Some(Item::action("upd-restart", t("updRestart"))),
            Upd::DebReady(_) => Some(Item::action("upd-opendeb", t("updDebReady"))),
            _ => None,
        }
    }

    fn settings_menu(&self) -> Item {
        use i18n::t;
        let ru = i18n::is_ru();
        let name = |l: &registry::Lang| if ru { l.name_ru } else { l.name_en };
        let cur = self.cfg.lang.clone();
        let mut langs: Vec<Item> = ["ru", "en", "uk"].iter().filter_map(|c| registry::LANGS.iter().find(|l| l.code == *c)).map(|l| Item::check(format!("lang:{}", l.code), name(l), l.code == cur)).collect();
        let mut regions = vec![];
        for (r, key) in ["regionEurope", "regionAsia", "regionMEA", "regionAmericas"].iter().enumerate() {
            let mut v: Vec<&registry::Lang> = registry::LANGS.iter().filter(|l| l.region as usize == r && !["ru", "en", "uk"].contains(&l.code)).collect();
            v.sort_by(|a, b| name(a).cmp(name(b)));
            let items = v.into_iter().map(|l| Item::check(format!("lang:{}", l.code), name(l), l.code == cur)).collect();
            regions.push(Item::Sub { label: t(key).into(), items });
        }
        langs.push(Item::Sub { label: t("menuOtherLanguages").into(), items: regions });
        let mut m = vec![Item::Sub { label: t("menuLanguage").into(), items: langs }];

        // punctuation: presets + checkboxes (same as on macOS)
        let bits = self.cfg.punct_bits & 63;
        let mut p = vec![];
        for (b, key) in [(63u32, "punctAsIs"), (62, "punctNoFinal"), (0, "punctNone")] { p.push(Item::check(format!("punct-mode:{b}"), t(key), bits == b)); }
        if ![63, 62, 0].contains(&bits) { p.push(Item::check("punct-custom", t("punctCustom"), true)); }
        p.push(Item::Sep);
        for (b, key) in [(1u32, "punctFinal"), (2, "punctInner"), (4, "punctCommas"), (8, "punctQE"), (16, "punctDash"), (32, "punctCapital")] {
            p.push(Item::check(format!("punct-bit:{b}"), t(key), bits & b != 0));
        }
        m.push(Item::Sub { label: t("menuPunct").into(), items: p });

        // file language: Auto + the languages whose model is on disk
        let mut fl = vec![Item::check("file-lang:auto", t("tfLangAuto"), self.cfg.file_lang == "auto")];
        let have = dictator_core::langid::downloaded_languages(&self.probe);
        if !have.is_empty() { fl.push(Item::Sep); }
        for c in have {
            if let Some(l) = registry::find(c) { fl.push(Item::check(format!("file-lang:{c}"), name(l), self.cfg.file_lang == c)); }
        }
        m.push(Item::Sub { label: t("menuFileLang").into(), items: fl });

        // transcript format
        let mut ff: Vec<Item> = [("txt", "tfFmtTxt"), ("md", "tfFmtMd"), ("srt", "tfFmtSrt"), ("vtt", "tfFmtVtt"), ("json", "tfFmtJson")]
            .iter().map(|(id, key)| Item::check(format!("file-fmt:{id}"), t(key), self.cfg.file_format == *id)).collect();
        ff.push(Item::Sep);
        ff.push(Item::check("file-ts", t("tfTimestamps"), self.cfg.file_timestamps));
        m.push(Item::Sub { label: t("menuFileFormat").into(), items: ff });

        m.push(Item::Sub { label: t("menuUILanguage").into(), items: [("auto", "uiAuto"), ("ru", "uiRu"), ("en", "uiEn")].iter().map(|(id, key)| Item::check(format!("ui:{id}"), t(key), self.cfg.ui_lang == *id)).collect() });
        m.push(Item::Sep);
        m.push(Item::check("space", t("menuSpace"), self.cfg.space_after));
        m.push(Item::check("sounds", t("menuSounds"), self.cfg.sounds));
        m.push(Item::check("autostart", t("menuLogin"), self.cfg.autostart));
        m.push(Item::check("autoupd", t("menuAutoCheck"), self.cfg.auto_update));
        m.push(Item::Sep);
        let key = hotkey::Spec::parse(&self.cfg.hotkey).map(|s| s.label()).unwrap_or_else(|| self.cfg.hotkey.clone());
        if self.session == platform::Session::Wayland {
            m.push(Item::disabled(if self.hotkey_ok { t("keyPortal") } else { t("toggleHint") }));
        } else {
            m.push(Item::action("assign", format!("{} [{}]", t("menuAssignKey"), key)));
        }
        let mode = match self.session {
            platform::Session::Wayland => t("modeWayland"),
            _ => t("modeFull"),
        };
        m.push(Item::disabled(format!("{}{}", t("menuMode"), mode)));
        m.push(Item::action("report", t("menuReport")));
        m.push(Item::action("log", t("menuShowLog")));
        Item::Sub { label: t("menuSettings").into(), items: m }
    }

    fn refresh_tray(&self) {
        if let Some(t) = &self.tray {
            t.set_menu(self.menu());
            self.refresh_tip();
        }
    }

    /// Icon and tooltip only (cheap: used for every progress step).
    fn refresh_tip(&self) {
        if let Some(t) = &self.tray {
            let rec = self.machine.state() == State::Recording;
            let tip = if rec {
                "Dictator — recording".to_string()
            } else if let Some(f) = &self.file {
                match f.pct { Some(p) => format!("Dictator — {} {p}%", i18n::t("tfProgress").trim_end_matches('…')), None => format!("Dictator — {}", i18n::t("tfProgress")) }
            } else if let Upd::Downloading(p) = self.upd {
                format!("Dictator — {} {p}%", i18n::t("updDownloading").trim_end_matches('…'))
            } else { "Dictator".to_string() };
            t.set_state(rec, &tip);
        }
    }

    fn on_menu(&mut self, id: String) {
        match id.as_str() {
            "toggle" => self.on_hotkey(),
            "space" => { self.cfg.space_after = !self.cfg.space_after; self.cfg.save(); }
            "sounds" => { self.cfg.sounds = !self.cfg.sounds; self.cfg.save(); }
            "autostart" => {
                let want = !self.cfg.autostart;
                match autostart::set(want) { Ok(()) => { self.cfg.autostart = want; self.cfg.save(); } Err(e) => log::warn!("dictator: autostart: {e}") }
            }
            "autoupd" => { self.cfg.auto_update = !self.cfg.auto_update; self.cfg.save(); }
            "clear" => self.machine.clear_recents(),
            "assign" => self.begin_learn(),
            "log" => platform::open_path(&settings::log_path()),
            "about" => {
                let t = format!("Dictator by it&. {VERSION}");
                platform::notify(&t, i18n::t("aboutText"));
                self.show_status(Visual::Status(Glyph::Check, tokens::color("accent.info")), &t, None, Some(Duration::from_millis(2500)));
            }
            "quit" => { let _ = self.proxy.send_event(Ev::Quit); }
            "file" => self.pick_file(),
            "file-cancel" => self.cancel_file(),
            "last-result" => { if let Some(p) = self.last_result.clone() { platform::reveal(&p); } }
            "file-ts" => { self.cfg.file_timestamps = !self.cfg.file_timestamps; self.cfg.save(); }
            "report" => self.make_report(),
            "upd-check" => self.start_update_check(true),
            "upd-install" => self.start_update_install(),
            "upd-notes" => { if let Upd::Available(i) = &self.upd { platform::open_url(&i.notes_url); } }
            "upd-skip" => { if let Upd::Available(i) = &self.upd { self.cfg.skip_version = i.version.clone(); self.cfg.save(); } self.upd = Upd::Idle; }
            "upd-later" => self.upd = Upd::Idle,
            "upd-restart" => self.restart_into_update(),
            "upd-opendeb" => { if let Upd::DebReady(p) = &self.upd { platform::open_path(p); } }
            s if s.starts_with("lang:") => self.select_language(s[5..].to_string()),
            s if s.starts_with("punct-mode:") => { if let Ok(b) = s[11..].parse::<u32>() { self.cfg.punct_bits = b & 63; self.cfg.save(); } }
            s if s.starts_with("punct-bit:") => { if let Ok(b) = s[10..].parse::<u32>() { self.cfg.punct_bits = (self.cfg.punct_bits ^ b) & 63; self.cfg.save(); } }
            s if s.starts_with("file-lang:") => { self.cfg.file_lang = s[10..].to_string(); self.cfg.save(); }
            s if s.starts_with("file-fmt:") => { if filejob::parse_format(&s[9..]).is_some() { self.cfg.file_format = s[9..].to_string(); self.cfg.save(); } }
            s if s.starts_with("ui:") => { self.cfg.ui_lang = s[3..].to_string(); self.cfg.save(); i18n::apply_setting(&self.cfg.ui_lang); }
            s if s.starts_with("recent:") => {
                if let Some(t) = s[7..].parse::<usize>().ok().and_then(|i| self.machine.recents().get(i).cloned()) { self.clip.send(Job::Copy(t)); }
            }
            _ => {}
        }
        self.refresh_tray();
    }

    fn notice(&mut self, glyph: Glyph, colour: &str, text: &str) {
        self.show_status(Visual::Status(glyph, tokens::color(colour)), text, None, Some(tokens::ms("hold.errorMs")));
    }

    fn make_report(&mut self) {
        let models: Vec<String> = std::fs::read_dir(settings::models_dir()).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".tzf") || n.ends_with(".bin") || n.ends_with(".onnx") || n.ends_with(".tpar")).collect()).unwrap_or_default();
        let sess = format!("{:?}", self.session);
        let sum = report::summary(VERSION, &sess, &self.cfg, &models, &format!("{:?}", self.kind));
        let dir = dirs::desktop_dir().filter(|d| d.is_dir()).or_else(dirs::document_dir).or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir);
        match report::build(&dir, sum, &settings::log_path()) {
            Ok(p) => {
                log::info!("dictator: report saved to {}", p.display());
                platform::notify("Dictator", &i18n::fmt("reportDone", &[("path", &p.display().to_string())]));
                self.show_status(Visual::Status(Glyph::Check, tokens::color("accent.success")), i18n::t("tfDone"), None, Some(tokens::ms("hold.successMs")));
                platform::reveal(&p);
            }
            Err(e) => { log::warn!("dictator: report failed: {e}"); self.notice(Glyph::Warning, "accent.error", i18n::t("reportFailed")); }
        }
    }

    // ───────── file transcription ─────────
    fn pick_file(&mut self) {
        if self.file.is_some() || self.picking { self.notice(Glyph::Clipboard, "accent.warning", i18n::t("tfBusyAlready")); return; }
        if self.machine.state() != State::Idle { self.notice(Glyph::Clipboard, "accent.warning", i18n::t("tfBusyRecording")); return; }
        self.picking = true;
        let title = i18n::t("tfPanelMessage");
        #[cfg(target_os = "macos")]
        { let r = dialog::pick(title); let _ = self.proxy.send_event(Ev::FilePicked(r)); }
        #[cfg(not(target_os = "macos"))]
        {
            let px = self.proxy.clone();
            std::thread::spawn(move || { let _ = px.send_event(Ev::FilePicked(dialog::pick(title))); });
        }
    }

    fn file_spec(&self, path: PathBuf) -> filejob::Spec {
        filejob::Spec {
            path,
            lang: if self.cfg.file_lang == "auto" || registry::find(&self.cfg.file_lang).is_none() { None } else { Some(self.cfg.file_lang.clone()) },
            fallback_lang: self.lang(),
            punct_bits: self.cfg.punct_bits & 63,
            format: filejob::parse_format(&self.cfg.file_format).unwrap_or(dictator_core::transcript::Format::Txt),
            timestamps: self.cfg.file_timestamps,
            ui_ru: i18n::is_ru(),
        }
    }

    fn start_file(&mut self, path: PathBuf) {
        if self.file.is_some() { self.notice(Glyph::Clipboard, "accent.warning", i18n::t("tfBusyAlready")); return; }
        if self.machine.state() != State::Idle { self.notice(Glyph::Clipboard, "accent.warning", i18n::t("tfBusyRecording")); return; }
        if !path.is_file() { self.notice(Glyph::Warning, "accent.error", i18n::t("fileBadPath")); return; }
        let spec = self.file_spec(path.clone());
        log::info!("dictator: file transcription started (language {}, format {})", spec.lang.as_deref().unwrap_or("auto"), spec.format.extension());
        let cancel = Arc::new(AtomicBool::new(false));
        self.file = Some(FileRun {
            cancel: cancel.clone(), duration: None, pct: None, stage: filejob::Stage::Reading, lang: None, cancelling: false,
            name: path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        });
        self.idle_until = None;
        let (eng, px) = (self.engine.clone(), self.proxy.clone());
        std::thread::Builder::new().name("file-job".into()).spawn(move || {
            let t0 = Instant::now();
            let mut last: Option<u8> = None;
            let mut dur = 0.0f64;
            let mut last_sent = Instant::now();
            let res = filejob::run(&eng, &spec, &cancel, &mut |n| {
                match &n {
                    filejob::Note::Duration(d) => dur = *d,
                    filejob::Note::Progress(p) => {
                        // one event per percent (or per 2 s when the length is unknown)
                        let pct = if dur > 0.0 { Some((p / dur * 100.0).clamp(0.0, 100.0) as u8) } else { None };
                        if pct.is_some() && pct == last { return; }
                        if pct.is_none() && last_sent.elapsed() < Duration::from_secs(2) { return; }
                        last = pct; last_sent = Instant::now();
                    }
                    _ => {}
                }
                let _ = px.send_event(Ev::File(FileMsg::Note(n)));
            });
            let saved = match &res {
                Ok(Some(f)) if f.segments > 0 => Some(save_result(&spec, &f.text)),
                _ => None,
            };
            log::info!("dictator: file transcription finished in {:.1}s ({})", t0.elapsed().as_secs_f64(), match &res { Ok(Some(_)) => "done", Ok(None) => "cancelled", Err(_) => "failed" });
            let _ = px.send_event(Ev::File(FileMsg::Done(res, saved)));
        }).ok();
        self.show_status(Visual::Status(Glyph::Clipboard, tokens::color("accent.info")), i18n::t("fileReading"), None, None);
        self.refresh_tray();
    }

    fn cancel_file(&mut self) {
        if let Some(f) = &mut self.file { f.cancel.store(true, Ordering::Relaxed); f.cancelling = true; }
    }

    fn file_overlay(&mut self) {
        let Some(f) = &self.file else { return };
        let (text, pct) = match f.stage {
            filejob::Stage::Reading => (i18n::t("fileReading").to_string(), None),
            filejob::Stage::Detecting => (i18n::t("tfDetecting").to_string(), None),
            filejob::Stage::LoadingModel => (i18n::t("tfLoadingModel").to_string(), None),
            filejob::Stage::Recognizing => match f.pct {
                Some(p) => (format!("{} {p}%", i18n::t("tfProgress").trim_end_matches('…')), Some(p)),
                None => (i18n::t("tfProgress").to_string(), None),
            },
        };
        self.show_status(Visual::Status(Glyph::Clipboard, tokens::color("accent.info")), &text, pct, None);
    }

    fn on_file_msg(&mut self, m: FileMsg) {
        match m {
            FileMsg::Note(n) => {
                let Some(f) = &mut self.file else { return };
                match n {
                    filejob::Note::Duration(d) => f.duration = Some(d),
                    filejob::Note::Stage(s) => f.stage = s,
                    filejob::Note::Language(l, s) => f.lang = Some((l, s)),
                    filejob::Note::Progress(p) => { if let Some(d) = f.duration { f.pct = Some((p / d * 100.0).clamp(0.0, 100.0) as u8); } }
                }
                self.file_overlay();
                self.refresh_tip();
            }
            FileMsg::Done(res, saved) => {
                let run = self.file.take();
                if self.args.open_file.is_some() {
                    match saved.as_ref() { Some(Ok(p)) => println!("TRANSCRIBED: {}", p.display()), _ => println!("TRANSCRIBE-NO-FILE") }
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                    if self.args.exit_after { self.quit_at = Some(Instant::now() + Duration::from_millis(300)); }
                }
                let close = |s: &mut App| { if let Some(o) = &mut s.overlay { o.begin_close(); s.overlay_next = Some(Instant::now()); } };
                match res {
                    Ok(None) => { self.show_status(Visual::Status(Glyph::Cross, tokens::color("accent.muted")), i18n::t("tfCancelled"), None, Some(tokens::ms("hold.cancelMs"))); }
                    Err(fail) => { let t = i18n::t(fail.key()); platform::notify("Dictator", t); self.notice(Glyph::Warning, "accent.error", t); }
                    Ok(Some(f)) if f.segments == 0 => { self.notice(Glyph::Warning, "accent.warning", i18n::t("tfEmpty")); }
                    Ok(Some(f)) => match saved {
                        Some(Ok(p)) => {
                            let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            let l = lang_name(&f.language);
                            let note = match f.source {
                                filejob::LangSource::Chosen => i18n::fmt("fileLangChosen", &[("lang", &l)]),
                                filejob::LangSource::Detected => i18n::fmt("fileLangDetected", &[("lang", &l)]),
                                filejob::LangSource::Fallback => i18n::fmt("fileLangFallback", &[("lang", &l)]),
                            };
                            platform::notify(&format!("{} — {}", i18n::t("fileDoneTitle"), run.as_ref().map(|r| r.name.clone()).unwrap_or_default()), &format!("{}\n{note}", p.display()));
                            self.show_status(Visual::Status(Glyph::Check, tokens::color("accent.success")), &format!("{} · {name}", i18n::t("tfDone")), None, Some(tokens::ms("hold.successMs") * 2));
                            self.last_result = Some(p);
                        }
                        Some(Err(e)) => { log::warn!("dictator: cannot save the transcript: {e}"); let t = i18n::t("tfErrSave"); platform::notify("Dictator", t); self.notice(Glyph::Warning, "accent.error", t); }
                        None => close(self),
                    },
                }
                // the engine may hold the file's model: warm the dictation model again
                self.loaded = false;
                self.preload();
                self.on_state(self.machine.state());
                self.maybe_check_updates();
            }
        }
    }

    // ───────── updates ─────────
    fn asset_key(&self) -> Option<String> { install::asset_key(&self.kind) }

    /// "On the way": after a dictation or a file job, if the last check was more than 24 h ago. No timers.
    fn maybe_check_updates(&mut self) {
        if self.cfg.auto_update && self.args.input_file.is_none() && self.args.open_file.is_none() && now_secs().saturating_sub(self.cfg.last_update_check) > 86_400 { self.start_update_check(false); }
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.checking { return; }
        match self.upd { Upd::Idle => {} Upd::Available(_) if manual => {} _ => return }
        self.checking = true;
        if manual { self.upd = Upd::Checking; } // background checks do not change the menu
        let (px, key) = (self.proxy.clone(), self.asset_key());
        self.cfg.last_update_check = now_secs();
        self.cfg.save();
        if manual { self.notice_plain(i18n::t("updChecking")); }
        std::thread::spawn(move || {
            let result = update::check(&update::Policy::production(), VERSION, key.as_deref());
            let _ = px.send_event(Ev::Update(UpdateMsg::Checked { manual, result }));
        });
    }

    fn notice_plain(&mut self, text: &str) {
        self.show_status(Visual::Status(Glyph::Download, tokens::color("accent.info")), text, None, Some(Duration::from_millis(2500)));
    }

    fn on_update_msg(&mut self, m: UpdateMsg) {
        match m {
            UpdateMsg::Checked { manual, result } => {
                self.checking = false;
                if matches!(self.upd, Upd::Checking) { self.upd = Upd::Idle; }
                match result {
                    Ok(update::Checked::UpToDate) => { log::info!("dictator: update check: up to date"); if manual { self.notice_plain(i18n::t("updUpToDate")); } }
                    Ok(update::Checked::Available(i)) => {
                        log::info!("dictator: update check: version {} is available", i.version);
                        if !manual && self.cfg.skip_version == i.version { return; }
                        let text = i18n::fmt("updAvailable", &[("v", &i.version)]);
                        platform::notify("Dictator", &text);
                        self.notice_plain(&text);
                        if matches!(self.upd, Upd::Idle | Upd::Available(_)) { self.upd = Upd::Available(i); }
                    }
                    Err(e) => { log::warn!("dictator: update check failed: {e}"); if manual { self.notice(Glyph::Warning, "accent.error", i18n::t("updCheckFailed")); } }
                }
            }
            UpdateMsg::Progress(p) => {
                if matches!(self.upd, Upd::Downloading(_)) {
                    self.upd = Upd::Downloading(p);
                    let t = format!("{} {p}%", i18n::t("updDownloading").trim_end_matches('…'));
                    self.show_status(Visual::Status(Glyph::Download, tokens::color("accent.info")), &t, Some(p), None);
                    self.refresh_tip();
                }
            }
            UpdateMsg::Downloaded(r) => self.on_downloaded(r),
        }
    }

    fn start_update_install(&mut self) {
        let Upd::Available(info) = &self.upd else { return };
        let info = info.clone();
        let Some(asset) = info.asset.clone() else { platform::open_url(&info.notes_url); return };
        if matches!(self.kind, install::Kind::Other | install::Kind::WindowsPortable) {
            self.notice_plain(i18n::t("updManualOnly"));
            platform::open_url(&info.notes_url);
            return;
        }
        let dest = install::destination(&self.kind, &asset);
        if let install::Kind::AppImage(p) = &self.kind {
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let probe = dir.join(format!(".dictator-write-test-{}", std::process::id()));
            if std::fs::write(&probe, b"").is_err() {
                self.notice_plain(i18n::t("updNoWrite"));
                platform::open_url(&info.notes_url);
                return;
            }
            let _ = std::fs::remove_file(probe);
        }
        self.upd = Upd::Downloading(0);
        self.show_status(Visual::Status(Glyph::Download, tokens::color("accent.info")), i18n::t("updDownloading"), Some(0), None);
        let px = self.proxy.clone();
        let (d2, a2) = (dest.clone(), asset.clone());
        self.pending_update = Some((dest, asset));
        std::thread::spawn(move || {
            let mut last = 255u8;
            let r = update::download(&update::Policy::production(), &a2, &d2, &mut |p| { if p != last { last = p; let _ = px.send_event(Ev::Update(UpdateMsg::Progress(p))); } });
            let _ = px.send_event(Ev::Update(UpdateMsg::Downloaded(r)));
        });
    }

    fn on_downloaded(&mut self, r: Result<(), String>) {
        let pending = self.pending_update.take();
        let close = |s: &mut App| { if let Some(o) = &mut s.overlay { o.begin_close(); s.overlay_next = Some(Instant::now()); } };
        let back_to_offer = |s: &mut App| { s.upd = Upd::Idle; };
        let (Some((dest, asset)), Ok(())) = (pending, r.clone()) else {
            let e = r.err().unwrap_or_default();
            log::warn!("dictator: update download failed: {e}");
            back_to_offer(self);
            let key = if e.contains("signature") || e.contains("sha256") || e.contains("size") { "updBadSignature" } else { "updFailed" };
            self.notice(Glyph::Warning, "accent.error", i18n::t(key));
            return;
        };
        // verified once more right before use (the file sits in a user folder between the two steps)
        if let Err(e) = update::verify_file(&update::Policy::production(), &dest, &asset) {
            log::warn!("dictator: update re-verification failed: {e}");
            let _ = std::fs::remove_file(&dest);
            back_to_offer(self);
            self.notice(Glyph::Warning, "accent.error", i18n::t("updBadSignature"));
            return;
        }
        match install::apply(&self.kind, &dest) {
            Ok(install::Outcome::QuitNow) => { log::info!("dictator: installer started, quitting"); let _ = self.proxy.send_event(Ev::Quit); }
            Ok(install::Outcome::RestartReady) => {
                log::info!("dictator: AppImage replaced");
                self.upd = Upd::Restart;
                close(self);
                platform::notify("Dictator", i18n::t("updRestart"));
                self.notice_plain(i18n::t("updRestart"));
            }
            Ok(install::Outcome::DebReady(p)) => {
                log::info!("dictator: .deb saved to {}", p.display());
                platform::notify(i18n::t("updDebReady"), &i18n::fmt("updDebBody", &[("path", &p.display().to_string())]));
                self.notice_plain(i18n::t("updDebReady"));
                self.upd = Upd::DebReady(p);
            }
            Err(e) => { log::warn!("dictator: cannot apply the update: {e}"); back_to_offer(self); self.notice(Glyph::Warning, "accent.error", i18n::t("updFailed")); }
        }
        self.refresh_tray();
    }

    fn restart_into_update(&mut self) {
        if let install::Kind::AppImage(p) = &self.kind { install::restart_appimage(p); let _ = self.proxy.send_event(Ev::Quit); }
    }

    // ───────── hotkey ─────────
    fn install_hotkey(&mut self) {
        if self.args.no_hotkey { return; }
        if self.session == platform::Session::Wayland {
            #[cfg(target_os = "linux")]
            {
                let spec = hotkey::Spec::parse(&self.cfg.hotkey).or_else(|| hotkey::Spec::parse("F6")).unwrap();
                let (p1, p2) = (self.proxy.clone(), self.proxy.clone());
                portal::start(portal::trigger_for(&spec), move || { let _ = p1.send_event(Ev::Hotkey); }, move |ok| { let _ = p2.send_event(Ev::PortalReady(ok)); });
            }
            log::info!("dictator: Wayland session: trying the GlobalShortcuts portal; `dictator --toggle` always works");
            return;
        }
        let px = self.proxy.clone();
        match hotkey::Hotkeys::new(move || { let _ = px.send_event(Ev::Hotkey); }) {
            Ok(mut h) => {
                let spec = hotkey::Spec::parse(&self.cfg.hotkey).or_else(|| hotkey::Spec::parse("F6")).unwrap();
                match h.set(&spec) {
                    Ok(()) => { self.hotkey_ok = true; log::info!("dictator: hotkey {spec} registered"); }
                    Err(e) => { log::warn!("dictator: cannot register {spec}: {e}"); }
                }
                self.hk = Some(h);
            }
            Err(e) => log::warn!("dictator: hotkeys unavailable: {e}"),
        }
    }

    fn begin_learn(&mut self) {
        if self.learn.is_some() { return; }
        if let (Some(h), Some(el)) = (&mut self.hk, unsafe_el()) {
            h.clear();
            self.learn = learn::Learn::open(el);
        }
        if self.learn.is_none() { self.restore_hotkey(); }
    }

    fn restore_hotkey(&mut self) {
        if let (Some(h), Some(s)) = (&mut self.hk, hotkey::Spec::parse(&self.cfg.hotkey)) { self.hotkey_ok = h.set(&s).is_ok(); }
    }

    fn learn_event(&mut self, e: &WindowEvent) {
        let Some(l) = &mut self.learn else { return };
        match l.event(e) {
            learn::Outcome::Pending => {}
            learn::Outcome::Cancel => { self.learn = None; self.restore_hotkey(); }
            learn::Outcome::Chosen(spec) => {
                let r = match &mut self.hk { Some(h) => h.set(&spec), None => Err("no hotkey backend".into()) };
                match r {
                    Ok(()) => {
                        self.cfg.hotkey = spec.to_string(); self.cfg.save(); self.hotkey_ok = true; self.learn = None;
                        self.show_status(Visual::Status(Glyph::Check, tokens::color("accent.success")), &format!("{} · {}", i18n::t("learnDone"), spec.label()), None, Some(Duration::from_millis(1500)));
                        self.refresh_tray();
                    }
                    Err(e) => { log::warn!("dictator: assign failed: {e}"); if let Some(l) = &mut self.learn { l.fail(i18n::t("learnFail")); } self.restore_hotkey_keep_learn(); }
                }
            }
        }
    }

    fn restore_hotkey_keep_learn(&mut self) { if let Some(h) = &mut self.hk { h.clear(); } }

    fn finish_frame(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        // overlay
        if let (Some(o), Some(next)) = (&mut self.overlay, self.overlay_next) {
            if now >= next {
                let lvl = if self.machine.state() == State::Recording { self.rec.as_ref().map(|r| r.level()).unwrap_or(0.0) } else { 0.0 };
                let t = o.tick(now, lvl);
                if !t.alive { self.overlay = None; self.overlay_next = None; } else { self.overlay_next = t.next; }
            }
        }
        if self.machine.state() == State::Recording {
            if self.rec.as_ref().map_or(false, |r| r.limit_reached()) { self.dispatch(Event::LimitReached); }
        }
        // auto dictation for tests
        if self.args.auto_dictate && !self.machine.model_loading && !self.auto_started && self.machine.state() == State::Idle && self.loaded { self.auto_started = true; self.on_hotkey(); }
        if self.args.auto_dictate && self.machine.state() == State::Recording && self.auto_stop_at.is_none() { self.auto_stop_at = Some(now + Duration::from_millis(self.args.hold_ms)); }
        if let Some(t) = self.auto_stop_at { if now >= t { self.auto_stop_at = None; self.on_hotkey(); } }
        if let Some(t) = self.quit_at { if now >= t { el.exit(); return; } }
        if let Some(t) = self.update_check_at {
            if now >= t { self.update_check_at = None; if self.cfg.auto_update { self.start_update_check(false); } }
        }
        if let Some(t) = self.idle_until {
            if now >= t {
                self.idle_until = None;
                if self.file.is_some() { /* the job holds the engine; the file job end re-arms the timer */ }
                else if self.load_secs <= tokens::f("limits.unloadMaxColdLoadSeconds") as f64 && self.machine.state() == State::Idle {
                    if let Ok(mut e) = self.engine.lock() { e.unload(); }
                    self.loaded = false;
                    log::info!("dictator: model unloaded after idle");
                }
            }
        }
        // sleep until the next thing that needs us (nothing at idle)
        let mut next: Option<Instant> = None;
        for t in [self.overlay_next, self.idle_until, self.update_check_at, self.quit_at, self.auto_stop_at, self.learn.as_ref().map(|l| l.timeout())].into_iter().flatten() {
            next = Some(next.map_or(t, |n| n.min(t)));
        }
        el.set_control_flow(match next { Some(t) => ControlFlow::WaitUntil(t), None => ControlFlow::Wait });
        if let Some(l) = &self.learn { if now >= l.timeout() { self.learn = None; self.restore_hotkey(); } }
    }
}

// The active event loop is only available inside callbacks; keep a pointer for helper methods called from them.
thread_local! { static EL: std::cell::Cell<*const ActiveEventLoop> = const { std::cell::Cell::new(std::ptr::null()) }; }
fn unsafe_el<'a>() -> Option<&'a ActiveEventLoop> {
    let p = EL.with(|c| c.get());
    if p.is_null() { None } else { Some(unsafe { &*p }) }
}
struct ElGuard;
impl ElGuard { fn set(el: &ActiveEventLoop) -> ElGuard { EL.with(|c| c.set(el as *const _)); ElGuard } }
impl Drop for ElGuard { fn drop(&mut self) { EL.with(|c| c.set(std::ptr::null())); } }

impl ApplicationHandler<Ev> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let _g = ElGuard::set(el);
        if self.started { return; }
        self.started = true;
        log::info!("dictator: Dictator {VERSION} started, session {:?}", self.session);
        if !self.args.no_tray {
            let px = self.proxy.clone();
            let t = Tray::new(self.menu(), Arc::new(move |id| { let _ = px.send_event(Ev::Menu(id)); }));
            if !t.available() && self.session != platform::Session::Windows { log::warn!("dictator: no tray host; the hotkey still works"); }
            self.tray = Some(t);
        }
        self.install_hotkey();
        install::cleanup_old();
        if let Some(f) = self.args.open_file.clone() { self.start_file(PathBuf::from(f)); }
        if self.cfg.auto_update && self.args.input_file.is_none() && !self.args.auto_dictate && self.args.open_file.is_none() { self.update_check_at = Some(Instant::now() + Duration::from_secs(45)); }
        if self.args.input_file.is_none() || self.args.auto_dictate { self.preload(); }
        if !self.has_model(&self.lang()) && !self.args.auto_dictate { let l = self.lang(); self.start_download(l); }
        self.refresh_tray();
        el.set_control_flow(ControlFlow::Wait);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, ev: Ev) {
        let _g = ElGuard::set(el);
        match ev {
            Ev::Hotkey => self.on_hotkey(),
            Ev::Menu(id) => self.on_menu(id),
            Ev::DeviceChanged => { if self.machine.state() == State::Recording { self.dispatch(Event::DeviceChanged); } }
            Ev::Recognized(r, _secs) => match r {
                Ok(t) => {
                    let bits = self.cfg.punct_bits & 63;
                    let t = if bits == 63 { t } else { dictator_core::punct::apply(&t, &dictator_core::punct::PunctOptions::from_bits(bits), &self.lang()) };
                    self.dispatch(Event::Recognized(t))
                }
                Err(e) => { log::warn!("dictator: recognition failed: {e}"); self.dispatch(Event::Failed(ErrorCode::Generic)); }
            },
            Ev::Loaded(r) => {
                self.machine.model_loading = false;
                match r {
                    Ok(s) => {
                        if s > 0.0 { self.load_secs = s; }
                        self.loaded = true;
                        log::info!("dictator: model ready ({s:.2}s)");
                        if self.machine.state() == State::Idle { self.idle_until = Some(Instant::now() + tokens::ms("limits.unloadAfterIdleSeconds") * 1000); }
                        if let Some(o) = &mut self.overlay { if self.downloading.is_none() && self.machine.state() == State::Idle { o.begin_close(); self.overlay_next = Some(Instant::now()); } }
                        if self.args.auto_dictate && self.args.input_file.is_some() { /* picked up in finish_frame */ }
                    }
                    Err(e) => { log::warn!("dictator: model load failed: {e}"); self.show_status(Visual::Status(Glyph::Warning, tokens::color("accent.error")), i18n::t("errGeneric"), None, Some(tokens::ms("hold.errorMs"))); }
                }
                self.refresh_tray();
            }
            Ev::DlProgress(p) => {
                self.downloading = Some(p);
                let (v, t) = (Visual::Status(Glyph::Download, tokens::color("accent.info")), format!("{} {}%", i18n::t("downloading").trim_end_matches('…'), p));
                self.show_status(v, &t, Some(p), None);
            }
            Ev::DlDone(lang, r) => {
                self.downloading = None;
                self.machine.model_loading = false;
                match r {
                    Ok(()) => {
                        if let Some(o) = &mut self.overlay { o.begin_close(); self.overlay_next = Some(Instant::now()); }
                        if lang != self.lang() { self.apply_language(lang); } else { self.preload(); }
                    }
                    Err(e) => {
                        log::warn!("dictator: download failed: {e}");
                        self.show_status(Visual::Status(Glyph::Warning, tokens::color("accent.error")), i18n::t("downloadFailed"), None, Some(tokens::ms("hold.errorMs")));
                    }
                }
            }
            Ev::Inserted(r) => { log::info!("dictator: insert result {r:?}"); match r {
                InsertResult::Inserted => self.dispatch(Event::Inserted),
                InsertResult::CopiedOnly => {
                    self.note_copy_only = true;
                    if self.session == platform::Session::Wayland { platform::notify("Dictator", i18n::t("copiedOnly")); }
                    self.dispatch(Event::FocusChanged);
                }
                InsertResult::Failed => { self.note_copy_only = true; self.dispatch(Event::FocusChanged); }
            } }
            Ev::PortalReady(ok) => { self.hotkey_ok = ok; self.refresh_tray(); }
            Ev::FilePicked(r) => {
                self.picking = false;
                match r {
                    Ok(Some(p)) => self.start_file(p),
                    Ok(None) => {}
                    Err(e) => { log::warn!("dictator: file dialog: {e}"); self.notice(Glyph::Warning, "accent.error", i18n::t("fileNoDialog")); }
                }
                self.refresh_tray();
            }
            Ev::File(m) => { self.on_file_msg(m); self.refresh_tray(); }
            Ev::Update(m) => { self.on_update_msg(m); self.refresh_tray(); }
            Ev::Quit => { el.exit(); }
        }
        self.finish_frame(el);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let _g = ElGuard::set(el);
        if self.learn.as_ref().map(|l| l.id()) == Some(id) {
            let done = matches!(e, WindowEvent::CloseRequested);
            self.learn_event(&e);
            if done { self.learn = None; }
        }
        let _ = (id, &self.overlay.as_ref().map(|o| o.id()));
        self.finish_frame(el);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let _g = ElGuard::set(el);
        self.finish_frame(el);
    }
}

/// `dictator --transcribe FILE …`: no window, no tray, no single-instance lock. Returns the exit code.
fn cli_transcribe(args: &Args, file: &str) -> i32 {
    let cfg = Settings::load();
    let fmt_name = args.format.clone().unwrap_or_else(|| cfg.file_format.clone());
    let Some(format) = filejob::parse_format(&fmt_name) else { eprintln!("unknown format {fmt_name:?} (txt, md, srt, vtt, json)"); return 2 };
    let lang_arg = args.lang.clone().unwrap_or_else(|| cfg.file_lang.clone());
    let lang = if lang_arg == "auto" { None } else if registry::find(&lang_arg).is_some() { Some(lang_arg.clone()) } else { eprintln!("unknown language {lang_arg:?} (auto or a code like ru, en, de)"); return 2 };
    let path = PathBuf::from(file);
    if !path.is_file() { eprintln!("{}: {}", i18n::t("fileBadPath"), path.display()); return 4; }
    let spec = filejob::Spec {
        path, lang, fallback_lang: cfg.lang.clone(), punct_bits: cfg.punct_bits & 63, format,
        timestamps: args.timestamps || cfg.file_timestamps, ui_ru: i18n::is_ru(),
    };
    let engine = Mutex::new(make_engine(args.models_dir.clone()));
    let cancel = AtomicBool::new(false);
    let (mut dur, mut last_pct) = (0.0f64, -1i32);
    let res = filejob::run(&engine, &spec, &cancel, &mut |n| match n {
        filejob::Note::Duration(d) => { dur = d; eprintln!("duration: {d:.1} s"); }
        filejob::Note::Stage(s) => eprintln!("{}", match s { filejob::Stage::Reading => "reading the file", filejob::Stage::Detecting => "detecting the language", filejob::Stage::LoadingModel => "loading the model", filejob::Stage::Recognizing => "transcribing" }),
        filejob::Note::Language(l, src) => eprintln!("language: {l} ({})", match src { filejob::LangSource::Chosen => "chosen", filejob::LangSource::Detected => "detected", filejob::LangSource::Fallback => "dictation language; detection was not sure" }),
        filejob::Note::Progress(p) => {
            let pct = if dur > 0.0 { (p / dur * 100.0) as i32 } else { -1 };
            if pct >= 0 && pct / 5 != last_pct / 5 { last_pct = pct; eprintln!("progress: {pct}%"); }
        }
    });
    match res {
        Err(f) => { eprintln!("error: {}", match &f { filejob::Failure::Failed(m) => format!("{} ({m})", i18n::t(f.key())), _ => i18n::t(f.key()).to_string() }); 1 }
        Ok(None) => { eprintln!("cancelled"); 1 }
        Ok(Some(f)) if f.segments == 0 => { eprintln!("{}", i18n::t("tfEmpty")); 3 }
        Ok(Some(f)) => {
            eprintln!("done: {:.1} s of audio, {} segments", f.duration, f.segments);
            match args.out.as_deref() {
                Some("-") => { print!("{}", f.text); use std::io::Write; let _ = std::io::stdout().flush(); 0 }
                Some(o) => match std::fs::write(o, &f.text) { Ok(()) => { println!("{o}"); 0 } Err(e) => { eprintln!("{}: {e}", i18n::t("tfErrSave")); 1 } },
                None => match filejob::save_next_to(&spec.path, spec.format.extension(), &f.text) {
                    Ok(p) => { println!("{}", p.display()); 0 }
                    Err(e) => { eprintln!("{}: {e}", i18n::t("tfErrSave")); 1 }
                },
            }
        }
    }
}

fn cli_check_update() -> i32 {
    let kind = install::detect();
    match update::check(&update::Policy::production(), VERSION, install::asset_key(&kind).as_deref()) {
        Ok(update::Checked::UpToDate) => { println!("up to date ({VERSION})"); 0 }
        Ok(update::Checked::Available(i)) => { println!("update available: {} ({}){}", i.version, i.notes_url, if i.asset.is_some() { "" } else { ", no file for this installation" }); 0 }
        Err(e) => { eprintln!("update check failed: {e}"); 1 }
    }
}

fn main() {
    if std::env::args().skip(1).any(|a| matches!(a.as_str(), "--transcribe" | "--version" | "-V" | "--help" | "-h" | "--check-update" | "--verify-manifest")) { platform::attach_console(); }
    let args = parse_args();
    i18n::init(None);
    let early_cfg = Settings::load();
    i18n::apply_setting(&early_cfg.ui_lang);
    logging::init(args.stderr_log);
    if args.check_update { std::process::exit(cli_check_update()); }
    if let Some(f) = args.transcribe.clone() { std::process::exit(cli_transcribe(&args, &f)); }
    if args.transcribe.is_none() && std::env::args().any(|a| a == "--transcribe") { eprintln!("usage: dictator --transcribe FILE [--format txt|md|srt|vtt|json] [--lang auto|CODE] [--out PATH|-]"); std::process::exit(2); }
    if args.toggle {
        if ipc::send("toggle") { return; }
        eprintln!("Dictator is not running");
        std::process::exit(1);
    }
    if !args.multi {
        if !platform::single_instance() || ipc::send("show") { eprintln!("Dictator is already running"); return; }
    }
    let cfg = Settings::load();
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() { eprintln!("No graphical session (DISPLAY/WAYLAND_DISPLAY not set)"); std::process::exit(2); }
    let mut b = EventLoop::<Ev>::with_user_event();
    #[cfg(target_os = "linux")]
    { use winit::platform::x11::EventLoopBuilderExtX11; if std::env::var_os("DISPLAY").is_some() { b.with_x11(); } }
    let el = b.build().expect("event loop");
    let proxy = el.create_proxy();
    if !args.multi {
        let px = proxy.clone();
        let _ = ipc::listen(move |m| { let _ = px.send_event(if m == "toggle" { Ev::Hotkey } else { Ev::Menu("about".into()) }); });
    }
    let mut app = App::new(proxy, args, cfg);
    let r = el.run_app(&mut app);
    if let Err(e) = r { eprintln!("event loop: {e}"); std::process::exit(1); }
}
