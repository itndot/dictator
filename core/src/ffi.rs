//! Стабильный C API (include/dictator_core.h). Все строки — UTF-8; возвращённые указатели действительны
//! до следующего вызова на том же объекте (если не сказано иное).
#![allow(clippy::missing_safety_doc)]
use crate::capture::Capture;
use crate::engine::Engine;
use crate::machine::*;
use crate::pause::PauseGate;
use crate::registry;
use crate::transcript::Segment;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::OnceLock;

unsafe fn cstr<'a>(p: *const c_char) -> &'a str {
    if p.is_null() { "" } else { CStr::from_ptr(p).to_str().unwrap_or("") }
}
unsafe fn put_err(e: &str, err: *mut c_char, len: usize) {
    if err.is_null() || len == 0 { return; }
    let mut n = e.len().min(len - 1);
    while !e.is_char_boundary(n) { n -= 1; }
    std::ptr::copy_nonoverlapping(e.as_ptr(), err as *mut u8, n);
    *err.add(n) = 0;
}

// ---------- реестр языков ----------
struct LangC { code: CString, file: CString, ru: CString, en: CString }
fn table() -> &'static Vec<LangC> {
    static T: OnceLock<Vec<LangC>> = OnceLock::new();
    T.get_or_init(|| registry::LANGS.iter().map(|l| LangC {
        code: CString::new(l.code).unwrap(), file: CString::new(l.file).unwrap(),
        ru: CString::new(l.name_ru).unwrap(), en: CString::new(l.name_en).unwrap(),
    }).collect())
}
#[no_mangle] pub extern "C" fn dc_version() -> u32 { 1 }
#[no_mangle] pub extern "C" fn dc_lang_count() -> u32 { registry::LANGS.len() as u32 }
#[no_mangle] pub extern "C" fn dc_lang_code(i: u32) -> *const c_char { table().get(i as usize).map_or(std::ptr::null(), |l| l.code.as_ptr()) }
#[no_mangle] pub extern "C" fn dc_lang_model_file(i: u32) -> *const c_char { table().get(i as usize).map_or(std::ptr::null(), |l| l.file.as_ptr()) }
#[no_mangle] pub extern "C" fn dc_lang_name_ru(i: u32) -> *const c_char { table().get(i as usize).map_or(std::ptr::null(), |l| l.ru.as_ptr()) }
#[no_mangle] pub extern "C" fn dc_lang_name_en(i: u32) -> *const c_char { table().get(i as usize).map_or(std::ptr::null(), |l| l.en.as_ptr()) }
/// 0 = Европа, 1 = Азия, 2 = Ближний Восток и Африка, 3 = Америка и Океания
#[no_mangle] pub extern "C" fn dc_lang_region(i: u32) -> i32 { registry::LANGS.get(i as usize).map_or(-1, |l| l.region as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_lang_find(code: *const c_char) -> i32 {
    let c = cstr(code);
    registry::find(c).and_then(|e| registry::LANGS.iter().position(|l| l.code == e.code)).map_or(-1, |i| i as i32)
}

// ---------- движок распознавания ----------
pub struct DcEngine { e: Engine, out: CString, file: CString }
impl DcEngine { pub(crate) fn engine_mut(&mut self) -> &mut Engine { &mut self.e } }
#[no_mangle] pub unsafe extern "C" fn dc_engine_new(models_dir: *const c_char) -> *mut DcEngine {
    Box::into_raw(Box::new(DcEngine { e: Engine::new(cstr(models_dir)), out: CString::default(), file: CString::default() }))
}
/// Дополнительный каталог поиска моделей (после основного).
#[no_mangle] pub unsafe extern "C" fn dc_engine_add_dir(e: *mut DcEngine, dir: *const c_char) { if let Some(e) = e.as_mut() { e.e.add_dir(cstr(dir)); } }
/// 1, если файл модели языка и VAD есть на диске.
#[no_mangle] pub unsafe extern "C" fn dc_engine_has_model(e: *const DcEngine, lang: *const c_char) -> i32 { e.as_ref().map_or(0, |e| e.e.has_model(cstr(lang)) as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_engine_free(e: *mut DcEngine) { if !e.is_null() { drop(Box::from_raw(e)); } }
#[no_mangle] pub unsafe extern "C" fn dc_engine_set_threads(e: *mut DcEngine, n: u32) { if let Some(e) = e.as_mut() { e.e.set_threads(n as usize); } }
/// Секунды загрузки (0 — уже загружена) или -1 при ошибке (причина в err).
#[no_mangle] pub unsafe extern "C" fn dc_engine_load(e: *mut DcEngine, lang: *const c_char, err: *mut c_char, err_len: usize) -> f64 {
    let Some(e) = e.as_mut() else { return -1.0 };
    match e.e.load(cstr(lang)) { Ok(t) => t, Err(m) => { put_err(&m, err, err_len); -1.0 } }
}
#[no_mangle] pub unsafe extern "C" fn dc_engine_unload(e: *mut DcEngine) { if let Some(e) = e.as_mut() { e.e.unload(); } }
#[no_mangle] pub unsafe extern "C" fn dc_engine_is_loaded(e: *const DcEngine) -> i32 { e.as_ref().map_or(0, |e| e.e.is_loaded() as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_engine_loaded_file(e: *mut DcEngine) -> *const c_char {
    let Some(e) = e.as_mut() else { return std::ptr::null() };
    e.file = CString::new(e.e.loaded_file()).unwrap_or_default();
    e.file.as_ptr()
}
/// Финальное распознавание. NULL при ошибке. Строка живёт до следующего вызова на этом движке.
#[no_mangle] pub unsafe extern "C" fn dc_engine_transcribe(e: *mut DcEngine, lang: *const c_char, pcm: *const f32, n: usize, err: *mut c_char, err_len: usize) -> *const c_char {
    let Some(e) = e.as_mut() else { return std::ptr::null() };
    let pcm: &[f32] = if pcm.is_null() || n == 0 { &[] } else { std::slice::from_raw_parts(pcm, n) };
    match e.e.transcribe(cstr(lang), pcm) {
        Ok(t) => { e.out = CString::new(t.replace('\0', "")).unwrap_or_default(); e.out.as_ptr() }
        Err(m) => { put_err(&m, err, err_len); std::ptr::null() }
    }
}

// ---------- автоопределение языка файла ----------
/// Сколько языков из реестра можно выбрать при автоопределении (модель скачана; варианты письма вроде ar-EG не считаются отдельно).
#[no_mangle] pub unsafe extern "C" fn dc_engine_detect_candidates(e: *const DcEngine) -> usize { e.as_ref().map_or(0, |e| crate::langid::downloaded_languages(&e.e).len()) }
/// Определяет язык по кускам звука (16 кГц mono f32): pieces[i] — lens[i] сэмплов. Среди скачанных моделей.
/// Возвращает 1 — уверенный ответ (код в lang_out), 0 — ответа нет (мало речи, одна модель или уверенность ниже порога;
/// если догадка есть, она всё равно в lang_out), -1 — ошибка (текст в err). p_out — вероятность (может быть NULL).
#[no_mangle] pub unsafe extern "C" fn dc_engine_detect_language(e: *mut DcEngine, pieces: *const *const f32, lens: *const usize, n_pieces: usize,
                                                                lang_out: *mut c_char, lang_len: usize, p_out: *mut f32, err: *mut c_char, err_len: usize) -> i32 {
    let Some(e) = e.as_mut() else { put_err("нет движка", err, err_len); return -1 };
    if lang_out.is_null() || lang_len == 0 { put_err("нет места для ответа", err, err_len); return -1 }
    *lang_out = 0;
    let mut v: Vec<&[f32]> = Vec::new();
    for i in 0..n_pieces { if !pieces.is_null() && !lens.is_null() { let p = *pieces.add(i); if !p.is_null() { v.push(std::slice::from_raw_parts(p, *lens.add(i))); } } }
    let cands = crate::langid::downloaded_languages(&e.e);
    match crate::langid::detect_raw(&mut e.e, &v, &cands) {
        Ok(Some(d)) => {
            put_err(&d.lang, lang_out, lang_len);
            if !p_out.is_null() { *p_out = d.p; }
            (d.p >= crate::langid::MIN_CONFIDENCE) as i32
        }
        Ok(None) => { if !p_out.is_null() { *p_out = 0.0; } 0 }
        Err(m) => { put_err(&m, err, err_len); -1 }
    }
}
/// Куски файла длительностью duration секунд: записывает до max пар (начало, длина) в секундах в out[2*i], out[2*i+1]; возвращает число пар.
#[no_mangle] pub unsafe extern "C" fn dc_detect_sample_ranges(duration: f64, out: *mut f64, max: usize) -> usize {
    let r = crate::langid::sample_ranges(duration);
    for (i, (s, l)) in r.iter().take(max).enumerate() { *out.add(2 * i) = *s; *out.add(2 * i + 1) = *l; }
    r.len().min(max)
}

// ---------- захват ----------
/// input_rate/channels — формат, в котором платформа отдаёт звук; max_seconds — лимит записи.
#[no_mangle] pub extern "C" fn dc_capture_new(input_rate: f64, channels: u32, max_seconds: u32) -> *mut Capture {
    Box::into_raw(Box::new(Capture::new(input_rate, channels, max_seconds)))
}
#[no_mangle] pub unsafe extern "C" fn dc_capture_free(c: *mut Capture) { if !c.is_null() { drop(Box::from_raw(c)); } }
/// Из аудио-колбэка: без аллокаций и блокировок. chans — массив из channels указателей на frames сэмплов.
#[no_mangle] pub unsafe extern "C" fn dc_capture_push_planar(c: *mut Capture, chans: *const *const f32, n_chans: u32, frames: usize) {
    let Some(c) = c.as_mut() else { return };
    let mut arr: [&[f32]; 8] = [&[]; 8];
    let k = (n_chans as usize).min(8);
    for (i, a) in arr.iter_mut().enumerate().take(k) { *a = std::slice::from_raw_parts(*chans.add(i), frames); }
    c.push_planar(&arr[..k], frames);
}
#[no_mangle] pub unsafe extern "C" fn dc_capture_push_interleaved(c: *mut Capture, data: *const f32, channels: u32, frames: usize) {
    let Some(c) = c.as_mut() else { return };
    c.push_interleaved(std::slice::from_raw_parts(data, frames * channels as usize), frames);
}
#[no_mangle] pub unsafe extern "C" fn dc_capture_level(c: *const Capture) -> f32 { c.as_ref().map_or(0.0, |c| c.level()) }
#[no_mangle] pub unsafe extern "C" fn dc_capture_available(c: *const Capture) -> usize { c.as_ref().map_or(0, |c| c.available()) }
#[no_mangle] pub unsafe extern "C" fn dc_capture_limit_reached(c: *const Capture) -> i32 { c.as_ref().map_or(0, |c| c.limit_reached() as i32) }
/// Читает накопленное (после остановки аудио). Возвращает число прочитанных сэмплов.
#[no_mangle] pub unsafe extern "C" fn dc_capture_read(c: *const Capture, out: *mut f32, max: usize) -> usize {
    match c.as_ref() { Some(c) if !out.is_null() => c.read(std::slice::from_raw_parts_mut(out, max)), _ => 0 }
}

// ---------- машина состояний ----------
pub struct DcMachine { m: Machine, text: CString, recent: CString }
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DcCommand { pub kind: i32, pub arg: i32, pub arg2: i32 }
// kind: 0 START_AUDIO, 1 STOP_AUDIO, 2 SHOW_OVERLAY(arg=OverlayKind, arg2=ErrorCode), 3 HIDE_OVERLAY, 4 INSERT_TEXT, 5 COPY_TEXT, 6 PLAY_SOUND(arg=Sound)
#[no_mangle] pub extern "C" fn dc_machine_new() -> *mut DcMachine {
    Box::into_raw(Box::new(DcMachine { m: Machine::new(), text: CString::default(), recent: CString::default() }))
}
#[no_mangle] pub unsafe extern "C" fn dc_machine_free(m: *mut DcMachine) { if !m.is_null() { drop(Box::from_raw(m)); } }
#[no_mangle] pub unsafe extern "C" fn dc_machine_state(m: *const DcMachine) -> i32 { m.as_ref().map_or(0, |m| m.m.state() as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_machine_set_model_loading(m: *mut DcMachine, v: i32) { if let Some(m) = m.as_mut() { m.m.model_loading = v != 0; } }
/// event: 0 HOTKEY, 1 AUDIO_STARTED, 2 AUDIO_FAILED(arg=ErrorCode), 3 DEVICE_CHANGED, 4 LIMIT_REACHED,
///        5 RECOGNIZED(text), 6 FAILED(arg=ErrorCode), 7 FOCUS_CHANGED, 8 INSERTED, 9 SECURE_FIELD.
/// Возвращает число команд, записанных в out (не более max). Текст INSERT_TEXT/COPY_TEXT — dc_machine_text().
#[no_mangle] pub unsafe extern "C" fn dc_machine_handle(m: *mut DcMachine, event: i32, arg: i32, text: *const c_char, out: *mut DcCommand, max: usize) -> usize {
    let Some(m) = m.as_mut() else { return 0 };
    let code = |a: i32| match a { 1 => ErrorCode::MicDenied, 2 => ErrorCode::AccessDenied, 3 => ErrorCode::NoSpeech, _ => ErrorCode::Generic };
    let ev = match event {
        0 => Event::Hotkey, 1 => Event::AudioStarted, 2 => Event::AudioFailed(code(arg)), 3 => Event::DeviceChanged,
        4 => Event::LimitReached, 5 => Event::Recognized(cstr(text).to_string()), 6 => Event::Failed(code(arg)),
        7 => Event::FocusChanged, 8 => Event::Inserted, 9 => Event::SecureField, _ => return 0,
    };
    let cmds = m.m.handle(ev);
    let mut n = 0;
    for c in cmds {
        if n >= max { break; }
        let d = match c {
            Command::StartAudio => DcCommand { kind: 0, ..Default::default() },
            Command::StopAudio => DcCommand { kind: 1, ..Default::default() },
            Command::ShowOverlay(k, e) => DcCommand { kind: 2, arg: k as i32, arg2: e as i32 },
            Command::HideOverlay => DcCommand { kind: 3, ..Default::default() },
            Command::InsertText(t) => { m.text = CString::new(t.replace('\0', "")).unwrap_or_default(); DcCommand { kind: 4, ..Default::default() } }
            Command::CopyText(t) => { m.text = CString::new(t.replace('\0', "")).unwrap_or_default(); DcCommand { kind: 5, ..Default::default() } }
            Command::PlaySound(s) => DcCommand { kind: 6, arg: s as i32, arg2: 0 },
        };
        *out.add(n) = d;
        n += 1;
    }
    n
}
#[no_mangle] pub unsafe extern "C" fn dc_machine_text(m: *const DcMachine) -> *const c_char { m.as_ref().map_or(std::ptr::null(), |m| m.text.as_ptr()) }
#[no_mangle] pub unsafe extern "C" fn dc_recents_count(m: *const DcMachine) -> usize { m.as_ref().map_or(0, |m| m.m.recents().len()) }
#[no_mangle] pub unsafe extern "C" fn dc_recents_get(m: *mut DcMachine, i: usize) -> *const c_char {
    let Some(m) = m.as_mut() else { return std::ptr::null() };
    match m.m.recents().get(i) { Some(t) => { m.recent = CString::new(t.replace('\0', "")).unwrap_or_default(); m.recent.as_ptr() } None => std::ptr::null() }
}
#[no_mangle] pub unsafe extern "C" fn dc_recents_clear(m: *mut DcMachine) { if let Some(m) = m.as_mut() { m.m.clear_recents(); } }

// ---------- знаки препинания ----------
thread_local! { static PUNCT_OUT: std::cell::RefCell<CString> = std::cell::RefCell::new(CString::default()); }
/// Применяет настройки знаков препинания к итоговому тексту (бит-маска `PunctOptions::BIT_*`, 63 — «как распознано»).
/// Указатель действителен до следующего вызова на том же потоке.
#[no_mangle] pub unsafe extern "C" fn dc_punct_apply(text: *const c_char, bits: u32, lang: *const c_char) -> *const c_char {
    let r = crate::punct::apply(cstr(text), &crate::punct::PunctOptions::from_bits(bits), cstr(lang));
    PUNCT_OUT.with(|o| { *o.borrow_mut() = CString::new(r.replace('\0', "")).unwrap_or_default(); o.borrow().as_ptr() })
}

// ---------- расшифровка файла ----------
/// Расшифровка файла: результат (сегменты со временем) и форматирование. Обычная диктовка этих функций не использует.
pub struct DcTranscript { raw: Vec<Segment>, view: Vec<Segment>, language: String, duration: f64, out: CString, seg_text: CString, lang_c: CString }
impl DcTranscript {
    fn new(raw: Vec<Segment>, language: String, duration: f64) -> DcTranscript {
        DcTranscript { view: raw.clone(), raw, lang_c: CString::new(language.clone()).unwrap_or_default(), language, duration, out: CString::default(), seg_text: CString::default() }
    }
}
/// Читает звук: записывает в buf до cap сэмплов (16 кГц, mono, f32) и возвращает их число; 0 — конец файла; <0 — ошибка.
pub type DcReadFn = unsafe extern "C" fn(user: *mut c_void, buf: *mut f32, cap: usize) -> i64;
/// Вызывается регулярно: pos_sec — сколько секунд звука уже разобрано. Ненулевой результат — отмена.
pub type DcProgressFn = unsafe extern "C" fn(user: *mut c_void, pos_sec: f64) -> i32;

/// Распознаёт поток звука целиком (минуты и часы), режа по паузам. Вызывать на фоновом потоке, не одновременно с другими
/// вызовами на этом движке. 0 — готово (*out — результат, освободить dc_transcript_free), 1 — отменено, -1 — ошибка (текст в err).
#[no_mangle] pub unsafe extern "C" fn dc_transcribe_stream(e: *mut DcEngine, lang: *const c_char, read: DcReadFn, progress: Option<DcProgressFn>, user: *mut c_void,
                                                           out: *mut *mut DcTranscript, err: *mut c_char, err_len: usize) -> i32 {
    dc_transcribe_stream_gated(e, lang, read, progress, user, std::ptr::null(), out, err, err_len)
}
/// То же с паузой: `gate` (может быть NULL) — объект из dc_pause_new, живёт не меньше вызова.
#[no_mangle] pub unsafe extern "C" fn dc_transcribe_stream_gated(e: *mut DcEngine, lang: *const c_char, read: DcReadFn, progress: Option<DcProgressFn>, user: *mut c_void,
                                                                 gate: *const DcPauseGate, out: *mut *mut DcTranscript, err: *mut c_char, err_len: usize) -> i32 {
    let Some(e) = e.as_mut() else { put_err("нет движка", err, err_len); return -1 };
    if out.is_null() { put_err("нет места для результата", err, err_len); return -1 }
    *out = std::ptr::null_mut();
    let mut rd = |b: &mut [f32]| -> Result<usize, String> {
        let n = read(user, b.as_mut_ptr(), b.len());
        if n < 0 { Err("ошибка чтения звука".to_string()) } else { Ok(n as usize) }
    };
    let mut pr = |p: f64| -> bool { progress.is_none_or(|f| f(user, p) == 0) };
    match crate::longform::transcribe_stream_gated(e.engine_mut(), cstr(lang), &mut rd, &mut pr, gate.as_ref().map(|g| &g.0)) {
        Ok(Some(t)) => { *out = Box::into_raw(Box::new(DcTranscript::new(t.segments, t.language, t.duration_sec))); 0 }
        Ok(None) => 1,
        Err(m) => { put_err(&m, err, err_len); -1 }
    }
}
// ---------- пауза задания ----------
pub struct DcPauseGate(PauseGate);
#[no_mangle] pub extern "C" fn dc_pause_new() -> *mut DcPauseGate { Box::into_raw(Box::new(DcPauseGate(PauseGate::new()))) }
/// Освобождать после того, как рабочий поток задания вышел из всех вызовов.
#[no_mangle] pub unsafe extern "C" fn dc_pause_free(g: *mut DcPauseGate) { if !g.is_null() { drop(Box::from_raw(g)); } }
#[no_mangle] pub unsafe extern "C" fn dc_pause_set(g: *const DcPauseGate, want: i32) { if let Some(g) = g.as_ref() { g.0.set_paused(want != 0); } }
#[no_mangle] pub unsafe extern "C" fn dc_pause_is_requested(g: *const DcPauseGate) -> i32 { g.as_ref().map_or(0, |g| g.0.is_requested() as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_pause_is_parked(g: *const DcPauseGate) -> i32 { g.as_ref().map_or(0, |g| g.0.is_parked() as i32) }
#[no_mangle] pub unsafe extern "C" fn dc_pause_park_count(g: *const DcPauseGate) -> u64 { g.as_ref().map_or(0, |g| g.0.park_count()) }
#[no_mangle] pub unsafe extern "C" fn dc_pause_cancel(g: *const DcPauseGate) { if let Some(g) = g.as_ref() { g.0.cancel(); } }
#[no_mangle] pub unsafe extern "C" fn dc_pause_finish(g: *const DcPauseGate) { if let Some(g) = g.as_ref() { g.0.finish(); } }
/// 1 — поток встал (или задание кончилось/отменено), 0 — лимит вышел или пауза не запрошена.
#[no_mangle] pub unsafe extern "C" fn dc_pause_wait_parked(g: *const DcPauseGate, limit_ms: u32) -> i32 {
    g.as_ref().map_or(1, |g| g.0.wait_parked(std::time::Duration::from_millis(limit_ms as u64)) as i32)
}
/// Для рабочего потока между шагами, которые делает сама оболочка. 1 — продолжать, 0 — задание отменено.
#[no_mangle] pub unsafe extern "C" fn dc_pause_checkpoint(g: *const DcPauseGate) -> i32 { g.as_ref().map_or(1, |g| g.0.checkpoint() as i32) }

#[no_mangle] pub unsafe extern "C" fn dc_transcript_free(t: *mut DcTranscript) { if !t.is_null() { drop(Box::from_raw(t)); } }
/// Применяет знаки препинания (маска как у dc_punct_apply) к сегментам; можно вызывать повторно с другой маской.
#[no_mangle] pub unsafe extern "C" fn dc_transcript_set_punct(t: *mut DcTranscript, bits: u32, lang: *const c_char) {
    if let Some(t) = t.as_mut() { t.view = crate::transcript::apply_punct(&t.raw, &crate::punct::PunctOptions::from_bits(bits), cstr(lang)); }
}
#[no_mangle] pub unsafe extern "C" fn dc_transcript_count(t: *const DcTranscript) -> usize { t.as_ref().map_or(0, |t| t.view.len()) }
/// Сегмент i: текст (до следующего вызова на этом объекте), время — в start/end (секунды).
#[no_mangle] pub unsafe extern "C" fn dc_transcript_segment(t: *mut DcTranscript, i: usize, start: *mut f64, end: *mut f64) -> *const c_char {
    let Some(t) = t.as_mut() else { return std::ptr::null() };
    let Some(s) = t.view.get(i) else { return std::ptr::null() };
    if !start.is_null() { *start = s.start; }
    if !end.is_null() { *end = s.end; }
    t.seg_text = CString::new(s.text.replace('\0', "")).unwrap_or_default();
    t.seg_text.as_ptr()
}
#[no_mangle] pub unsafe extern "C" fn dc_transcript_duration(t: *const DcTranscript) -> f64 { t.as_ref().map_or(0.0, |t| t.duration) }
#[no_mangle] pub unsafe extern "C" fn dc_transcript_language(t: *const DcTranscript) -> *const c_char { t.as_ref().map_or(std::ptr::null(), |t| t.lang_c.as_ptr()) }
/// Текст результата в формате: 0 txt, 1 markdown, 2 srt, 3 vtt, 4 json. file — имя исходного файла, date — дата для заголовка markdown,
/// timestamps — `[mm:ss]` у абзацев markdown, ui_ru — подписи заголовка по-русски. Указатель действителен до следующего вызова на этом объекте.
#[no_mangle] pub unsafe extern "C" fn dc_transcript_format(t: *mut DcTranscript, fmt: i32, file: *const c_char, date: *const c_char, timestamps: i32, ui_ru: i32) -> *const c_char {
    let Some(t) = t.as_mut() else { return std::ptr::null() };
    let Some(f) = crate::transcript::Format::from_index(fmt) else { return std::ptr::null() };
    let o = crate::transcript::FormatOptions { file_name: cstr(file), duration_sec: t.duration, language: &t.language, date: cstr(date), timestamps: timestamps != 0, ui_ru: ui_ru != 0 };
    let s = crate::transcript::format(&t.view, f, &o);
    t.out = CString::new(s.replace('\0', "")).unwrap_or_default();
    t.out.as_ptr()
}

#[cfg(test)]
mod transcript_ffi_tests {
    use super::*;
    #[test]
    fn formats_through_the_c_api() {
        let raw = vec![Segment { start: 0.5, end: 2.0, text: "Привет, мир.".into(), para: false }, Segment { start: 3.0, end: 4.0, text: "Пока.".into(), para: false }];
        let t = Box::into_raw(Box::new(DcTranscript::new(raw, "ru".into(), 4.0)));
        unsafe {
            assert_eq!(dc_transcript_count(t), 2);
            let (mut a, mut b) = (0.0, 0.0);
            assert_eq!(CStr::from_ptr(dc_transcript_segment(t, 1, &mut a, &mut b)).to_str().unwrap(), "Пока.");
            assert_eq!((a, b), (3.0, 4.0));
            assert!(dc_transcript_segment(t, 2, &mut a, &mut b).is_null());
            let file = CString::new("a.wav").unwrap(); let date = CString::new("2027-01-01").unwrap();
            let j = CStr::from_ptr(dc_transcript_format(t, 4, file.as_ptr(), date.as_ptr(), 0, 1)).to_str().unwrap().to_string();
            assert!(j.contains("\"language\": \"ru\"") && j.contains("\"text\": \"Привет, мир.\""));
            assert!(dc_transcript_format(t, 9, file.as_ptr(), date.as_ptr(), 0, 1).is_null());
            dc_transcript_set_punct(t, 0, c"ru".as_ptr());
            let s = CStr::from_ptr(dc_transcript_format(t, 0, file.as_ptr(), date.as_ptr(), 0, 1)).to_str().unwrap();
            assert_eq!(s, "привет мир. Пока\n".replace("мир.", "мир"));
            dc_transcript_free(t);
        }
    }
}
