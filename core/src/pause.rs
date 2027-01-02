//! Пауза долгой работы (расшифровка файла) на время диктовки.
//!
//! Один объект на задание. У него один «хозяин» — оболочка: она ставит `set_paused(true)`, когда начинается диктовка, и
//! `set_paused(false)`, когда диктовка полностью закончилась (любым путём). Рабочий поток задания в безопасных местах
//! (между вызовами tinyasr — ничего не потеряно и не пересчитывается) вызывает `checkpoint()`: пока пауза запрошена,
//! он спит на условной переменной, не тратя процессор. Пауза не меняет вычисления, поэтому результат задания с любым числом
//! пауз в любых местах побайтно совпадает с результатом без пауз.
//!
//! Оболочке, которая хочет гарантировать, что процессор свободен, перед своим распознаванием вызывает `wait_parked(лимит)`:
//! она дожидается, пока рабочий поток реально встал (или задание кончилось). Если за лимит не встал (кусок ещё считается),
//! оболочка всё равно распознаёт — у диктовки и файла разные движки, так что это только немного медленнее, а не потеря текста.
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    /// Хозяин просит паузу.
    want: bool,
    /// Рабочий поток сейчас спит в `checkpoint`.
    parked: bool,
    /// Задание отменено: `checkpoint` не блокирует и возвращает `false`.
    cancelled: bool,
    /// Задание закончилось (успех, ошибка или отмена): ждать паузы незачем.
    finished: bool,
    /// Сколько раз рабочий поток реально вставал (для проверок и журнала).
    parks: u64,
}

#[derive(Default)]
pub struct PauseGate {
    s: Mutex<State>,
    cv: Condvar,
}

impl PauseGate {
    pub fn new() -> PauseGate {
        PauseGate::default()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.s.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Хозяин: запросить (`true`) или снять (`false`) паузу. Можно вызывать сколько угодно раз подряд.
    pub fn set_paused(&self, want: bool) {
        let mut s = self.lock();
        if s.want != want {
            s.want = want;
            self.cv.notify_all();
        }
    }
    /// Хозяин: пауза запрошена (не обязательно, что поток уже встал).
    pub fn is_requested(&self) -> bool {
        self.lock().want
    }
    /// Хозяин: рабочий поток спит на паузе.
    pub fn is_parked(&self) -> bool {
        self.lock().parked
    }
    /// Хозяин: сколько раз поток вставал на паузу.
    pub fn park_count(&self) -> u64 {
        self.lock().parks
    }
    /// Хозяин: отмена задания. Будит поток, спящий на паузе; дальше `checkpoint` всегда `false`. Пауза при этом не снимается
    /// и не нужна: отменённое задание не ждёт.
    pub fn cancel(&self) {
        let mut s = self.lock();
        s.cancelled = true;
        self.cv.notify_all();
    }
    pub fn is_cancelled(&self) -> bool {
        self.lock().cancelled
    }
    /// Хозяин: задание закончилось; все, кто ждёт паузы, просыпаются. Вызывать один раз на любом пути выхода.
    pub fn finish(&self) {
        let mut s = self.lock();
        s.finished = true;
        s.parked = false;
        self.cv.notify_all();
    }
    /// Хозяин: ждёт, пока поток реально встал на запрошенную паузу или задание кончилось/отменено. `true` — можно считать,
    /// что процессор свободен; `false` — вышел лимит или пауза не запрошена.
    pub fn wait_parked(&self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        let mut s = self.lock();
        loop {
            if s.finished || s.cancelled || (s.want && s.parked) {
                return true;
            }
            if !s.want {
                return false;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            s = self.cv.wait_timeout(s, end - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Рабочий поток: безопасная точка. Пока пауза запрошена — спит. `false` — задание отменено, надо выйти.
    pub fn checkpoint(&self) -> bool {
        let mut s = self.lock();
        if s.cancelled {
            return false;
        }
        if !s.want {
            return true;
        }
        s.parked = true;
        s.parks += 1;
        self.cv.notify_all();
        while s.want && !s.cancelled {
            s = self.cv.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        s.parked = false;
        self.cv.notify_all();
        !s.cancelled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    use std::thread;

    /// Тест не должен висеть: всё, что ждёт, ждёт с лимитом.
    fn join_within(h: thread::JoinHandle<()>, secs: u64) {
        let end = Instant::now() + Duration::from_secs(secs);
        while !h.is_finished() {
            assert!(Instant::now() < end, "deadlock: worker did not finish");
            thread::sleep(Duration::from_millis(2));
        }
        h.join().unwrap();
    }

    #[test]
    fn checkpoint_passes_when_not_paused() {
        let g = PauseGate::new();
        assert!(g.checkpoint());
        assert!(!g.wait_parked(Duration::from_millis(5)), "no pause requested — nothing to wait for");
    }

    #[test]
    fn worker_parks_and_resumes() {
        let g = Arc::new(PauseGate::new());
        let done = Arc::new(AtomicU64::new(0));
        g.set_paused(true);
        let h = {
            let (g, done) = (g.clone(), done.clone());
            thread::spawn(move || {
                for _ in 0..1000 {
                    assert!(g.checkpoint());
                    done.fetch_add(1, Ordering::SeqCst);
                }
            })
        };
        assert!(g.wait_parked(Duration::from_secs(5)));
        let at = done.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(30));
        assert_eq!(done.load(Ordering::SeqCst), at, "no progress while paused");
        assert!(g.is_parked());
        g.set_paused(false);
        join_within(h, 5);
        assert_eq!(done.load(Ordering::SeqCst), 1000);
        assert!(!g.is_parked());
    }

    #[test]
    fn many_random_pauses_never_lose_or_repeat_a_step() {
        let g = Arc::new(PauseGate::new());
        let steps = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let (g, steps) = (g.clone(), steps.clone());
            thread::spawn(move || {
                for i in 0..3000u32 {
                    assert!(g.checkpoint());
                    steps.lock().unwrap().push(i);
                    if i % 50 == 0 {
                        thread::sleep(Duration::from_micros(200));
                    }
                }
            })
        };
        let owner = {
            let (g, stop) = (g.clone(), stop.clone());
            thread::spawn(move || {
                let mut x = 12345u64;
                while !stop.load(Ordering::SeqCst) {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    g.set_paused(true);
                    let _ = g.wait_parked(Duration::from_millis(20));
                    thread::sleep(Duration::from_micros((x >> 40) % 500));
                    g.set_paused(false);
                    thread::sleep(Duration::from_micros((x >> 20) % 300));
                }
            })
        };
        join_within(worker, 20);
        stop.store(true, Ordering::SeqCst);
        join_within(owner, 5);
        let v = steps.lock().unwrap();
        assert_eq!(*v, (0..3000u32).collect::<Vec<_>>());
    }

    #[test]
    fn cancel_wakes_a_parked_worker() {
        let g = Arc::new(PauseGate::new());
        g.set_paused(true);
        let got = Arc::new(AtomicBool::new(true));
        let h = {
            let (g, got) = (g.clone(), got.clone());
            thread::spawn(move || got.store(g.checkpoint(), Ordering::SeqCst))
        };
        assert!(g.wait_parked(Duration::from_secs(5)));
        g.cancel();
        join_within(h, 5);
        assert!(!got.load(Ordering::SeqCst), "checkpoint reports cancellation");
        assert!(!g.checkpoint(), "stays cancelled");
        assert!(g.wait_parked(Duration::from_millis(1)), "cancelled job needs no waiting");
    }

    #[test]
    fn finish_releases_waiters_and_timeout_is_bounded() {
        let g = Arc::new(PauseGate::new());
        g.set_paused(true);
        let t0 = Instant::now();
        assert!(!g.wait_parked(Duration::from_millis(40)), "worker busy: wait times out");
        assert!(t0.elapsed() >= Duration::from_millis(35) && t0.elapsed() < Duration::from_secs(2));
        let h = {
            let g = g.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(20));
                g.finish();
            })
        };
        assert!(g.wait_parked(Duration::from_secs(5)));
        join_within(h, 5);
    }

    #[test]
    fn repeated_set_and_resume_before_worker_arrives() {
        let g = PauseGate::new();
        for _ in 0..100 {
            g.set_paused(true);
            g.set_paused(true);
            g.set_paused(false);
        }
        assert!(g.checkpoint());
        assert_eq!(g.park_count(), 0);
    }
}
