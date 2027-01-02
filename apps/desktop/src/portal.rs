//! Wayland: global shortcut through the XDG Desktop Portal (org.freedesktop.portal.GlobalShortcuts).
//! Works only where the compositor implements it (recent KDE Plasma, GNOME 48+); the user confirms the key in a system dialog.
//! Nothing here is required: if the portal is missing the app keeps running and `dictator --toggle` still works.
use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";

/// Returns Err immediately if the portal is not available; otherwise blocks forever in a thread, calling `on_press` on activation.
pub fn start(preferred: String, on_press: impl Fn() + Send + 'static, on_ready: impl Fn(bool) + Send + 'static) {
    std::thread::Builder::new().name("portal".into()).spawn(move || {
        match run(&preferred, &on_press, &on_ready) {
            Ok(()) => {}
            Err(e) => { log::warn!("dictator: GlobalShortcuts portal unavailable: {e}"); on_ready(false); }
        }
    }).ok();
}

fn token(kind: &str) -> String { format!("dictator_{kind}_{}", std::process::id()) }

fn request_path(conn: &Connection, tok: &str) -> Result<String, String> {
    let name = conn.unique_name().ok_or("no unique name")?.as_str().trim_start_matches(':').replace('.', "_");
    Ok(format!("/org/freedesktop/portal/desktop/request/{name}/{tok}"))
}

fn run(preferred: &str, on_press: &dyn Fn(), on_ready: &dyn Fn(bool)) -> Result<(), String> {
    let e = |x: zbus::Error| x.to_string();
    let conn = Connection::session().map_err(e)?;
    let portal = Proxy::new(&conn, DEST, PATH, IFACE).map_err(e)?;
    // the portal must expose the interface (version property)
    let _: u32 = portal.get_property("version").map_err(|x| format!("no GlobalShortcuts: {x}"))?;

    // CreateSession → Response(session_handle)
    let tok = token("create");
    let req = request_path(&conn, &tok)?;
    let req_proxy = Proxy::new(&conn, DEST, req.as_str(), "org.freedesktop.portal.Request").map_err(e)?;
    let mut resp = req_proxy.receive_signal("Response").map_err(e)?;
    let mut opts: HashMap<&str, Value> = HashMap::new();
    opts.insert("handle_token", Value::from(tok.as_str()));
    opts.insert("session_handle_token", Value::from(token("session")));
    portal.call_method("CreateSession", &(opts,)).map_err(e)?;
    let msg = resp.next().ok_or("no response to CreateSession")?;
    let (code, results): (u32, HashMap<String, OwnedValue>) = msg.body().deserialize().map_err(|x| x.to_string())?;
    if code != 0 { return Err(format!("CreateSession refused ({code})")); }
    let session: String = results.get("session_handle").and_then(|v| v.try_clone().ok()).and_then(|v| String::try_from(v).ok()).ok_or("no session handle")?;

    // BindShortcuts
    let mut props: HashMap<&str, Value> = HashMap::new();
    props.insert("description", Value::from("Start / stop dictation"));
    props.insert("preferred_trigger", Value::from(preferred));
    let session_path = ObjectPath::try_from(session.as_str()).map_err(|x| x.to_string())?;
    let mut bopts: HashMap<&str, Value> = HashMap::new();
    let bind_token = token("bind");
    bopts.insert("handle_token", Value::from(bind_token.as_str()));
    let _: OwnedObjectPath = portal.call("BindShortcuts", &(&session_path, vec![("dictate", props)], "", bopts)).map_err(e)?;
    log::info!("dictator: GlobalShortcuts portal session ready");
    on_ready(true);

    let mut act = portal.receive_signal("Activated").map_err(e)?;
    while let Some(m) = act.next() {
        let b = m.body();
        let parsed: Result<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>), _> = b.deserialize();
        if let Ok((_, id, _, _)) = parsed { if id == "dictate" { on_press(); } }
    }
    Ok(())
}

/// "Ctrl+Alt+Space" → "CTRL+ALT+space" (the format the portal expects); keys we cannot express are left to the user's choice.
pub fn trigger_for(spec: &crate::hotkey::Spec) -> String {
    let mut s = String::new();
    if spec.ctrl { s += "CTRL+"; }
    if spec.alt { s += "ALT+"; }
    if spec.shift { s += "SHIFT+"; }
    if spec.sup { s += "LOGO+"; }
    let k = &spec.key;
    let key = if let Some(l) = k.strip_prefix("Key") { l.to_lowercase() } else if let Some(d) = k.strip_prefix("Digit") { d.to_string() } else { k.to_string() };
    s + &key
}
