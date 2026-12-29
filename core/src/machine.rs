//! Машина состояний диктовки: чистая логика без платформенного кода. Оболочка исполняет команды.
//! idle → recording → finalizing → inserting → idle.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum State { Idle = 0, Recording = 1, Finalizing = 2, Inserting = 3 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ErrorCode { Generic = 0, MicDenied = 1, AccessDenied = 2, NoSpeech = 3 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Hotkey,
    AudioStarted,
    AudioFailed(ErrorCode),
    DeviceChanged,
    LimitReached,
    Recognized(String),
    Failed(ErrorCode),
    FocusChanged,
    /// Фокус в поле пароля: текст только копируется.
    SecureField,
    Inserted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Sound { Start = 0, Stop = 1, Error = 2 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum OverlayKind { Recording = 0, Processing = 1, Success = 2, FocusChanged = 3, Error = 4, Loading = 5, Cancelled = 6, SecureField = 7 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    StartAudio,
    StopAudio,
    ShowOverlay(OverlayKind, ErrorCode),
    HideOverlay,
    InsertText(String),
    CopyText(String),
    PlaySound(Sound),
}

pub const RECENTS_MAX: usize = 10;

pub struct Machine {
    state: State,
    cancel: bool,
    start_pending: bool,
    pub model_loading: bool,
    pending_text: String,
    recents: Vec<String>,
}

impl Default for Machine { fn default() -> Self { Self::new() } }

impl Machine {
    pub fn new() -> Machine {
        Machine { state: State::Idle, cancel: false, start_pending: false, model_loading: false, pending_text: String::new(), recents: vec![] }
    }
    pub fn state(&self) -> State { self.state }
    pub fn recents(&self) -> &[String] { &self.recents }
    pub fn clear_recents(&mut self) { self.recents.clear(); }

    fn err(code: ErrorCode) -> Vec<Command> {
        vec![Command::PlaySound(Sound::Error), Command::ShowOverlay(OverlayKind::Error, code)]
    }

    pub fn handle(&mut self, e: Event) -> Vec<Command> {
        use Command::*;
        use Event as E;
        use State::*;
        match (self.state, e) {
            (Idle, E::Hotkey) => {
                if self.model_loading { return vec![ShowOverlay(OverlayKind::Loading, ErrorCode::Generic)]; }
                if self.start_pending { return vec![]; }
                self.start_pending = true;
                vec![PlaySound(Sound::Start), StartAudio]
            }
            (Idle, E::AudioStarted) if self.start_pending => {
                self.start_pending = false;
                self.state = Recording;
                vec![ShowOverlay(OverlayKind::Recording, ErrorCode::Generic)]
            }
            (Idle, E::AudioFailed(c)) => { self.start_pending = false; Self::err(c) }
            (Recording, E::Hotkey) | (Recording, E::LimitReached) | (Recording, E::DeviceChanged) => {
                self.state = Finalizing;
                self.cancel = false;
                vec![StopAudio, PlaySound(Sound::Stop), ShowOverlay(OverlayKind::Processing, ErrorCode::Generic)]
            }
            (Finalizing, E::Hotkey) => {
                self.cancel = true;
                vec![ShowOverlay(OverlayKind::Cancelled, ErrorCode::Generic)]
            }
            (Finalizing, E::Recognized(t)) => {
                let clean = t.trim().to_string();
                self.state = Idle;
                if clean.is_empty() { self.cancel = false; return Self::err(ErrorCode::NoSpeech); }
                self.recents.insert(0, clean.clone());
                self.recents.truncate(RECENTS_MAX);
                if self.cancel { self.cancel = false; return vec![HideOverlay]; }
                self.state = Inserting;
                self.pending_text = clean.clone();
                vec![InsertText(clean)]
            }
            (Finalizing, E::Failed(c)) => { self.state = Idle; self.cancel = false; Self::err(c) }
            (Inserting, E::Inserted) => { self.state = Idle; vec![ShowOverlay(OverlayKind::Success, ErrorCode::Generic)] }
            (Inserting, E::FocusChanged) => {
                self.state = Idle;
                vec![CopyText(std::mem::take(&mut self.pending_text)), ShowOverlay(OverlayKind::FocusChanged, ErrorCode::Generic)]
            }
            (Inserting, E::SecureField) => {
                self.state = Idle;
                vec![CopyText(std::mem::take(&mut self.pending_text)), ShowOverlay(OverlayKind::SecureField, ErrorCode::Generic)]
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    use Event as E;

    fn rec(m: &mut Machine) {
        assert_eq!(m.handle(E::Hotkey), vec![PlaySound(Sound::Start), StartAudio]);
        assert_eq!(m.handle(E::AudioStarted), vec![ShowOverlay(OverlayKind::Recording, ErrorCode::Generic)]);
        assert_eq!(m.state(), State::Recording);
    }

    #[test]
    fn happy_path() {
        let mut m = Machine::new();
        rec(&mut m);
        assert_eq!(m.handle(E::Hotkey), vec![StopAudio, PlaySound(Sound::Stop), ShowOverlay(OverlayKind::Processing, ErrorCode::Generic)]);
        assert_eq!(m.handle(E::Recognized(" привет ".into())), vec![InsertText("привет".into())]);
        assert_eq!(m.state(), State::Inserting);
        assert_eq!(m.handle(E::Hotkey), vec![]);
        assert_eq!(m.handle(E::Inserted), vec![ShowOverlay(OverlayKind::Success, ErrorCode::Generic)]);
        assert_eq!(m.state(), State::Idle);
        assert_eq!(m.recents(), ["привет"]);
    }

    #[test]
    fn cancel_goes_to_recents_only() {
        let mut m = Machine::new();
        rec(&mut m);
        m.handle(E::Hotkey);
        assert_eq!(m.handle(E::Hotkey), vec![ShowOverlay(OverlayKind::Cancelled, ErrorCode::Generic)]);
        assert_eq!(m.handle(E::Recognized("текст".into())), vec![HideOverlay]);
        assert_eq!(m.state(), State::Idle);
        assert_eq!(m.recents(), ["текст"]);
    }

    #[test]
    fn errors_and_silence() {
        let mut m = Machine::new();
        rec(&mut m);
        m.handle(E::Hotkey);
        let c = m.handle(E::Recognized("   ".into()));
        assert_eq!(c, vec![PlaySound(Sound::Error), ShowOverlay(OverlayKind::Error, ErrorCode::NoSpeech)]);
        assert!(m.recents().is_empty());
        rec(&mut m);
        m.handle(E::Hotkey);
        assert_eq!(m.handle(E::Failed(ErrorCode::Generic))[1], ShowOverlay(OverlayKind::Error, ErrorCode::Generic));
        assert_eq!(m.state(), State::Idle);
        assert_eq!(m.handle(E::Hotkey), vec![PlaySound(Sound::Start), StartAudio]);
        assert_eq!(m.handle(E::AudioFailed(ErrorCode::MicDenied))[1], ShowOverlay(OverlayKind::Error, ErrorCode::MicDenied));
        assert_eq!(m.state(), State::Idle);
        rec(&mut m);
    }

    #[test]
    fn limit_device_change_and_focus() {
        let mut m = Machine::new();
        rec(&mut m);
        assert_eq!(m.handle(E::LimitReached)[0], StopAudio);
        m.handle(E::Recognized("а".into()));
        assert_eq!(m.handle(E::FocusChanged), vec![CopyText("а".into()), ShowOverlay(OverlayKind::FocusChanged, ErrorCode::Generic)]);
        rec(&mut m);
        assert_eq!(m.handle(E::DeviceChanged)[0], StopAudio);
        m.handle(E::Failed(ErrorCode::Generic));
        assert_eq!(m.state(), State::Idle);
    }

    #[test]
    fn secure_field_copies_with_own_status() {
        let mut m = Machine::new();
        rec(&mut m);
        m.handle(E::Hotkey);
        m.handle(E::Recognized("пароль".into()));
        assert_eq!(m.handle(E::SecureField), vec![CopyText("пароль".into()), ShowOverlay(OverlayKind::SecureField, ErrorCode::Generic)]);
        assert_eq!(m.state(), State::Idle);
    }

    #[test]
    fn model_loading_and_stray_events() {
        let mut m = Machine::new();
        m.model_loading = true;
        assert_eq!(m.handle(E::Hotkey), vec![ShowOverlay(OverlayKind::Loading, ErrorCode::Generic)]);
        assert_eq!(m.state(), State::Idle);
        m.model_loading = false;
        assert_eq!(m.handle(E::Recognized("x".into())), vec![]);
        assert_eq!(m.handle(E::Inserted), vec![]);
        assert_eq!(m.handle(E::AudioStarted), vec![]);
    }

    #[test]
    fn recents_limited_to_ten() {
        let mut m = Machine::new();
        for i in 0..12 {
            rec(&mut m);
            m.handle(E::Hotkey);
            m.handle(E::Recognized(format!("t{i}")));
            m.handle(E::Inserted);
        }
        assert_eq!(m.recents().len(), 10);
        assert_eq!(m.recents()[0], "t11");
        m.clear_recents();
        assert!(m.recents().is_empty());
    }
}
