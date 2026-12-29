//! Tray icon and menu. The menu is described once (`Item`) and rendered by muda (Windows) or StatusNotifierItem (Linux).
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum Item {
    Action { id: String, label: String, enabled: bool },
    Check { id: String, label: String, checked: bool },
    Sub { label: String, items: Vec<Item> },
    Sep,
}

impl Item {
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Item { Item::Action { id: id.into(), label: label.into(), enabled: true } }
    pub fn disabled(label: impl Into<String>) -> Item { Item::Action { id: String::new(), label: label.into(), enabled: false } }
    pub fn check(id: impl Into<String>, label: impl Into<String>, checked: bool) -> Item { Item::Check { id: id.into(), label: label.into(), checked } }
}

pub type OnClick = Arc<dyn Fn(String) + Send + Sync>;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon-64.png");

pub fn icon_rgba(recording: bool) -> (u32, u32, Vec<u8>) {
    let mut dec = png::Decoder::new(ICON_PNG);
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().expect("icon png");
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).expect("icon frame");
    let (w, h) = (info.width, info.height);
    let mut px = buf[..info.buffer_size()].to_vec();
    if info.color_type == png::ColorType::Rgb {
        let mut o = Vec::with_capacity((w * h * 4) as usize);
        for c in px.chunks(3) { o.extend_from_slice(&[c[0], c[1], c[2], 255]); }
        px = o;
    }
    if recording {
        // red dot in the lower right corner
        let (cx, cy, rad) = (w as f32 * 0.74, h as f32 * 0.74, w as f32 * 0.22);
        for y in 0..h { for x in 0..w {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if d <= rad { let i = ((y * w + x) * 4) as usize; px[i..i + 4].copy_from_slice(&[0xFF, 0x5A, 0x47, 255]); }
        } }
    }
    (w, h, px)
}

// ───────────────────────── Linux: StatusNotifierItem ─────────────────────────
#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};

    struct T { items: Vec<Item>, on: OnClick, tip: String, rec: bool }

    fn conv(items: &[Item], on: &OnClick) -> Vec<ksni::MenuItem<T>> {
        use ksni::menu::*;
        items.iter().map(|it| match it {
            Item::Sep => ksni::MenuItem::Separator,
            Item::Action { id, label, enabled } => {
                let (id, on) = (id.clone(), on.clone());
                StandardItem { label: label.clone(), enabled: *enabled, activate: Box::new(move |_: &mut T| on(id.clone())), ..Default::default() }.into()
            }
            Item::Check { id, label, checked } => {
                let (id, on) = (id.clone(), on.clone());
                CheckmarkItem { label: label.clone(), checked: *checked, activate: Box::new(move |_: &mut T| on(id.clone())), ..Default::default() }.into()
            }
            Item::Sub { label, items } => SubMenu { label: label.clone(), submenu: conv(items, on), ..Default::default() }.into(),
        }).collect()
    }

    impl ksni::Tray for T {
        fn id(&self) -> String { "dictator".into() }
        fn title(&self) -> String { "Dictator".into() }
        fn category(&self) -> ksni::Category { ksni::Category::ApplicationStatus }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let (w, h, rgba) = icon_rgba(self.rec);
            let mut argb = Vec::with_capacity(rgba.len());
            for p in rgba.chunks(4) { argb.extend_from_slice(&[p[3], p[0], p[1], p[2]]); }
            vec![ksni::Icon { width: w as i32, height: h as i32, data: argb }]
        }
        fn tool_tip(&self) -> ksni::ToolTip { ksni::ToolTip { title: self.tip.clone(), ..Default::default() } }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> { conv(&self.items, &self.on) }
    }

    pub struct Tray(Option<Handle<T>>);

    impl Tray {
        pub fn new(items: Vec<Item>, on: OnClick) -> Tray {
            let t = T { items, on, tip: "Dictator".into(), rec: false };
            match t.spawn() {
                Ok(h) => Tray(Some(h)),
                Err(e) => { log::warn!("dictator: tray unavailable (no StatusNotifier host?): {e}"); Tray(None) }
            }
        }
        pub fn available(&self) -> bool { self.0.is_some() }
        pub fn set_menu(&self, items: Vec<Item>) { if let Some(h) = &self.0 { h.update(|t| t.items = items); } }
        pub fn set_state(&self, rec: bool, tip: &str) { if let Some(h) = &self.0 { let tip = tip.to_string(); h.update(|t| { t.rec = rec; t.tip = tip; }); } }
    }
}

// ───────────────────────── Windows / macOS (dev): muda + tray-icon ─────────────────────────
#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    fn append_all(items: &[Item], add: &mut dyn FnMut(&dyn muda::IsMenuItem)) {
        for it in items {
            match it {
                Item::Sep => add(&PredefinedMenuItem::separator()),
                Item::Action { id, label, enabled } => add(&MenuItem::with_id(id.as_str(), label, *enabled && !id.is_empty(), None)),
                Item::Check { id, label, checked } => add(&CheckMenuItem::with_id(id.as_str(), label, true, *checked, None)),
                Item::Sub { label, items } => {
                    let s = Submenu::new(label, true);
                    append_all(items, &mut |m| { let _ = s.append(m); });
                    add(&s);
                }
            }
        }
    }

    fn build(items: &[Item]) -> Menu {
        let m = Menu::new();
        append_all(items, &mut |i| { let _ = m.append(i); });
        m
    }

    pub struct Tray(Option<TrayIcon>);

    fn icon(rec: bool) -> Option<Icon> { let (w, h, px) = icon_rgba(rec); Icon::from_rgba(px, w, h).ok() }

    impl Tray {
        /// Must be called on the thread that runs the event loop.
        pub fn new(items: Vec<Item>, on: OnClick) -> Tray {
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| on(e.id.0)));
            let mut b = TrayIconBuilder::new().with_menu(Box::new(build(&items))).with_tooltip("Dictator");
            if let Some(i) = icon(false) { b = b.with_icon(i); }
            match b.build() {
                Ok(t) => Tray(Some(t)),
                Err(e) => { log::warn!("dictator: tray unavailable: {e}"); Tray(None) }
            }
        }
        pub fn available(&self) -> bool { self.0.is_some() }
        pub fn set_menu(&self, items: Vec<Item>) { if let Some(t) = &self.0 { t.set_menu(Some(Box::new(build(&items)))); } }
        pub fn set_state(&self, rec: bool, tip: &str) {
            if let Some(t) = &self.0 { let _ = t.set_icon(icon(rec)); let _ = t.set_tooltip(Some(tip)); }
        }
    }
}

pub use imp::Tray;
