#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Dictator for Windows and Linux: tray + global hotkey + microphone + pill overlay + paste, on top of dictator-core.
mod audio;
mod autostart;
mod hotkey;
mod i18n;
mod ipc;
mod learn;
mod logging;
mod models;
mod overlay;
mod paste;
mod platform;
#[cfg(target_os = "linux")]
mod portal;
mod settings;
mod sound;
mod tokens;
mod tray;

use dictator_core::engine::Engine;
use dictator_core::machine::{Command, ErrorCode, Event, Machine, OverlayKind, Sound, State};
use dictator_core::registry;
use overlay::{Glyph, Overlay, Visual};
use paste::{ClipWorker, InsertResult, Job};
use settings::Settings;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray::{Item, Tray};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

/// CI sets BETA_VERSION (e.g. 0.4.2-beta.14) so the About box matches the package name.
const VERSION: &str = match option_env!("BETA_VERSION") { Some(v) => v, None => env!("CARGO_PKG_VERSION") };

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
    Quit,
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
            "--version" | "-V" => { println!("Dictator {VERSION}"); std::process::exit(0); }
            "--help" | "-h" => {
                println!("Dictator {VERSION} — local push-to-talk dictation\n\n  dictator              run in the tray\n  dictator --toggle     start/stop dictation in the running instance (for Wayland shortcuts)\n\nTest options: --input-file F.f32 --no-hotkey --no-tray --auto-dictate --insert stdout --exit-after --lang L --models-dir D --hold-ms N --allow-multiple --stderr-log");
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
}

impl App {
    fn new(proxy: EventLoopProxy<Ev>, args: Args, cfg: Settings) -> App {
        let mut eng = Engine::new(args.models_dir.clone().map(Into::into).unwrap_or_else(settings::models_dir));
        for d in settings::bundled_model_dirs() { eng.add_dir(d); }
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        eng.set_threads(if n <= 2 { n } else { (n / 2).min(8) });
        App {
            proxy, args, cfg, machine: Machine::new(), engine: Arc::new(Mutex::new(eng)), loaded: false, load_secs: 0.0, rec: None,
            overlay: None, overlay_next: None, learn: None, tray: None, hk: None, clip: ClipWorker::new(), focus0: 0, note_copy_only: false,
            downloading: None, idle_until: None, quit_at: None, auto_stop_at: None, auto_started: false, started: false,
            session: platform::session(), hotkey_ok: false,
        }
    }

    // ───────── model ─────────
    fn lang(&self) -> String { self.args.lang.clone().unwrap_or_else(|| self.cfg.lang.clone()) }

    fn has_model(&self, lang: &str) -> bool { self.engine.lock().map(|e| e.has_model(lang)).unwrap_or(false) }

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
        if let Ok(mut e) = self.engine.lock() { e.unload(); }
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
        let label = match self.machine.state() {
            State::Idle if self.machine.model_loading => Item::disabled(t("menuLoading")),
            State::Idle => Item::action("toggle", t("menuStart")),
            State::Recording => Item::action("toggle", t("menuStop")),
            _ => Item::disabled(t("menuBusy")),
        };
        m.push(label);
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
        m.push(Item::Sub { label: t("menuLanguage").into(), items: langs });
        m.push(Item::Sep);
        let mut recents: Vec<Item> = self.machine.recents().iter().enumerate().map(|(i, r)| {
            let one: String = r.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = if one.chars().count() > 56 { one.chars().take(56).collect::<String>() + "…" } else { one };
            Item::action(format!("recent:{i}"), short)
        }).collect();
        if recents.is_empty() { recents.push(Item::disabled(t("menuEmpty"))); } else { recents.push(Item::Sep); recents.push(Item::action("clear", t("menuClear"))); }
        m.push(Item::Sub { label: t("menuRecents").into(), items: recents });
        m.push(Item::Sep);
        m.push(Item::check("space", t("menuSpace"), self.cfg.space_after));
        m.push(Item::check("sounds", t("menuSounds"), self.cfg.sounds));
        m.push(Item::check("autostart", t("menuLogin"), self.cfg.autostart));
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
        m.push(Item::action("log", t("menuShowLog")));
        m.push(Item::action("about", t("menuAbout")));
        m.push(Item::Sep);
        m.push(Item::action("quit", t("menuQuit")));
        m
    }

    fn refresh_tray(&self) {
        if let Some(t) = &self.tray {
            t.set_menu(self.menu());
            let rec = self.machine.state() == State::Recording;
            t.set_state(rec, if rec { "Dictator — recording" } else { "Dictator" });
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
            "clear" => self.machine.clear_recents(),
            "assign" => self.begin_learn(),
            "log" => platform::open_path(&settings::log_path()),
            "about" => {
                let t = format!("Dictator by it&. {VERSION}");
                platform::notify(&t, i18n::t("aboutText"));
                self.show_status(Visual::Status(Glyph::Check, tokens::color("accent.info")), &t, None, Some(Duration::from_millis(2500)));
            }
            "quit" => { let _ = self.proxy.send_event(Ev::Quit); }
            s if s.starts_with("lang:") => self.select_language(s[5..].to_string()),
            s if s.starts_with("recent:") => {
                if let Some(t) = s[7..].parse::<usize>().ok().and_then(|i| self.machine.recents().get(i).cloned()) { self.clip.send(Job::Copy(t)); }
            }
            _ => {}
        }
        self.refresh_tray();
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
        if let Some(t) = self.idle_until {
            if now >= t {
                self.idle_until = None;
                if self.load_secs <= tokens::f("limits.unloadMaxColdLoadSeconds") as f64 && self.machine.state() == State::Idle {
                    if let Ok(mut e) = self.engine.lock() { e.unload(); }
                    self.loaded = false;
                    log::info!("dictator: model unloaded after idle");
                }
            }
        }
        // sleep until the next thing that needs us (nothing at idle)
        let mut next: Option<Instant> = None;
        for t in [self.overlay_next, self.idle_until, self.quit_at, self.auto_stop_at, self.learn.as_ref().map(|l| l.timeout())].into_iter().flatten() {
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
                Ok(t) => self.dispatch(Event::Recognized(t)),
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

fn main() {
    let args = parse_args();
    i18n::init(None);
    logging::init(args.stderr_log);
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
