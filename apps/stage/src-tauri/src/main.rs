//! The Stage: a transparent, monitor-sized, click-through window that hosts the character renderer.
//!
//! This file is glue. The decisions live in `overlay-core` (when to accept the mouse, how often to sample)
//! and the Win32 calls live in `platform-win`. What happens here:
//!
//! 1. Create the window: transparent, no frame, always on top, no taskbar button, never takes focus.
//! 2. Keep a background thread that watches the global cursor and flips the window between "mouse falls
//!    through" and "mouse lands on her" using the hit-map the renderer publishes.
//! 3. Stream the cursor position to the renderer (so she can look at it even while clicks fall through).
//! 4. Hide the window while a full-screen app is in front.
//! 5. Run the engine thread (`engine.rs`). It outlives the window: "Hide Stage" in the tray destroys the window,
//!    and she carries on living without a body until the Stage is shown again.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clips;
mod engine;
mod listen;
mod perception;
mod plans;
mod quick;
mod selftest;
mod talk_key;
mod voice;

use brain::{BodyView, Floor};
use overlay_core::{ClickThrough, HitMap, Shape, sample_interval_ms, should_hide};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tauri::ipc::Response;
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Listener, Manager, PhysicalPosition, PhysicalSize, RunEvent, State,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const STAGE: &str = "stage";
const COMPANION: &str = "companion";
/// The longest message the chat window will pass on. (The brain ignores anything it cannot match anyway;
/// this just keeps a pasted novel from travelling through the channels.)
const MAX_CHAT_CHARS: usize = 400;
/// How far above the bottom of the screen her feet rest (the floor line). The renderer is told this number, so the
/// engine and the renderer agree on what "height above the floor" means.
const FLOOR_MARGIN_PX: f64 = 48.0;

/// Set `COMPANION_LOG=1` to print what the native side is doing (first-run checks, debugging).
fn logging() -> bool {
    std::env::var_os("COMPANION_LOG").is_some()
}

/// State shared between the command handlers (called by the renderer) and the cursor thread.
#[derive(Default)]
struct Shared {
    hit_map: HitMap,
    /// The renderer has drawn a frame; the window may be shown.
    ready: bool,
    /// A full-screen app is in front; the window is hidden.
    hidden: bool,
}

type SharedState = Arc<Mutex<Shared>>;

/// Tracks the Stage window's life. Each window gets a flag that its cursor thread watches; clearing the flag
/// tells that thread to finish.
#[derive(Default)]
struct StageControl {
    alive: Mutex<Option<Arc<AtomicBool>>>,
}

impl StageControl {
    fn is_open(&self) -> bool {
        self.alive
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }
}

/// Locks the shared state. If another thread panicked while holding the lock we still want to carry on,
/// because the data (a list of shapes and two flags) cannot be left half-updated in a harmful way.
fn lock(shared: &SharedState) -> MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Serialize, Clone)]
struct CursorEvent {
    /// Logical (CSS) pixels from the Stage window's top-left corner. May be outside the window.
    x: f64,
    y: f64,
}

#[derive(Serialize, Clone)]
struct VisibilityEvent {
    visible: bool,
}

// ---- commands the renderer can call ------------------------------------------------------------------

/// The renderer publishes where she is (in CSS pixels) whenever it changes.
#[tauri::command]
fn set_hit_shapes(shapes: Vec<Shape>, state: State<'_, SharedState>) {
    if logging() {
        eprintln!("[stage] hit-map updated: {} shapes", shapes.len());
    }
    lock(&state).hit_map = HitMap::new(shapes);
}

/// The renderer has drawn its first frame. Show the window, unless a full-screen app is in front.
#[tauri::command]
fn stage_ready(window: WebviewWindow, state: State<'_, SharedState>) {
    if logging() {
        eprintln!("[stage] renderer drew its first frame; showing window");
    }
    let mut shared = lock(&state);
    shared.ready = true;
    if !shared.hidden {
        let _ = window.show();
    }
}

/// The renderer reports how much floor it has (Stage pixels) and learns where she is and what she is doing.
/// Called when the Stage starts and again after a resize.
#[tauri::command]
fn engine_attach(
    min_x: f64,
    max_x: f64,
    hide_inset: f64,
    peek_inset: f64,
    engine: State<'_, engine::EngineHandle>,
) -> Result<BodyView, String> {
    let sane = [min_x, max_x, hide_inset, peek_inset]
        .iter()
        .all(|v| v.is_finite());
    if !sane || max_x < min_x || hide_inset < 0.0 || peek_inset < 0.0 {
        return Err(format!(
            "bad floor {min_x}..{max_x} (insets {hide_inset}, {peek_inset})"
        ));
    }
    engine.attach(Floor {
        min_x,
        max_x,
        hide_inset,
        peek_inset,
    })
}

/// The window edges she can sit on right now (the watcher also sends a `surfaces` event whenever they change).
#[tauri::command]
fn get_surfaces(state: State<'_, perception::SurfacesState>) -> Vec<brain::Perch> {
    state.latest()
}

/// The renderer reports what the user did to her: pick her up, let go, poke her, come near.
#[tauri::command]
fn engine_body_event(
    event: engine::BodyEvent,
    engine: State<'_, engine::EngineHandle>,
) -> Result<(), String> {
    engine.body_event(event)
}

/// The chat window sends what the user typed. Her answer comes back as a `said` event.
#[tauri::command]
fn chat_send(text: String, engine: State<'_, engine::EngineHandle>) -> Result<(), String> {
    let text: String = text.trim().chars().take(MAX_CHAT_CHARS).collect();
    if text.is_empty() {
        return Ok(());
    }
    engine.chat(text)
}

/// What the settings panel shows. The key itself is never sent to the page: only whether one is stored.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    settings: provider::settings::Settings,
    has_key: bool,
    /// "secure" (Windows Credential Manager) or "session" (kept in memory until she quits).
    key_storage: &'static str,
    /// True when `COMPANION_*` environment variables override the saved settings (development).
    env_override: bool,
    /// False when this run has nowhere to save settings.
    can_save: bool,
}

fn stored_key() -> Option<String> {
    platform_win::credential::read(provider::settings::KEY_NAME)
        .ok()
        .flatten()
}

#[tauri::command]
fn ai_settings_get(file: State<'_, engine::SettingsFile>) -> SettingsView {
    let settings = file
        .0
        .as_deref()
        .map(provider::settings::Settings::load)
        .unwrap_or_default();
    SettingsView {
        settings,
        has_key: stored_key().is_some(),
        key_storage: match platform_win::credential::storage() {
            platform_win::credential::Storage::Secure => "secure",
            platform_win::credential::Storage::Session => "session",
        },
        env_override: std::env::var_os("COMPANION_PROVIDER").is_some(),
        can_save: file.0.is_some(),
    }
}

/// Saves the choices (and a new key, if one was typed), then makes the engine use them. Nothing is saved unless the
/// whole combination would work, and the reason is returned as text for the panel to show.
#[tauri::command]
fn ai_settings_save(
    settings: provider::settings::Settings,
    key: Option<String>,
    file: State<'_, engine::SettingsFile>,
    engine: State<'_, engine::EngineHandle>,
) -> Result<(), String> {
    let path = file
        .0
        .as_deref()
        .ok_or("this run has no place to save settings")?;
    let new_key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    let effective_key = new_key.clone().or_else(stored_key);
    // "Remember what we talk about" belongs to the memory panel. This panel never changes it, whatever the page sent.
    let mut settings = settings;
    let stored = provider::settings::Settings::load(path);
    settings.keep_hers(&stored);
    settings.validate(effective_key.as_deref())?;
    if let Some(key) = &new_key {
        platform_win::credential::write(provider::settings::KEY_NAME, key)
            .map_err(|e| e.to_string())?;
    }
    settings
        .save(path)
        .map_err(|e| format!("could not save: {e}"))?;
    engine.reconfigure()
}

/// The choices about her, as the settings panel shows them.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct HerView {
    gravity: bool,
    life_simulation: bool,
    size: f64,
    always_on_top: bool,
    voice_muted: bool,
    weather_city: String,
    /// `None` where "start with Windows" does not exist.
    start_with_windows: Option<bool>,
    can_save: bool,
    /// Where animation clips go, and which slots have one.
    clips_folder: Option<String>,
    clips: Vec<&'static str>,
}

/// The same choices coming back from the panel.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct HerChoices {
    gravity: bool,
    life_simulation: bool,
    size: f64,
    always_on_top: bool,
    voice_muted: bool,
    weather_city: String,
}

/// A full-screen app is in front.
struct Fullscreen(AtomicBool);

/// Whether the Stage stays in front. Shared with the cursor thread, which re-asserts it.
struct OnTop(AtomicBool);

/// The tray's "Mute voice" tick, kept so the settings panel can update it.
struct MuteItem(CheckMenuItem<tauri::Wry>);

/// Applies the choice to the voice and the tray tick. Saving it is the caller's job.
fn apply_mute(app: &AppHandle, muted: bool) {
    app.state::<voice::Voice>().set_muted(muted);
    if let Some(item) = app.try_state::<MuteItem>() {
        let _ = item.0.set_checked(muted);
    }
}

fn saved_settings(app: &AppHandle) -> provider::settings::Settings {
    app.state::<engine::SettingsFile>()
        .0
        .as_deref()
        .map(provider::settings::Settings::load)
        .unwrap_or_default()
}

#[tauri::command]
fn her_get(app: AppHandle) -> HerView {
    let settings = saved_settings(&app);
    HerView {
        gravity: settings.gravity,
        life_simulation: settings.life_simulation,
        size: settings.size(),
        always_on_top: settings.always_on_top,
        voice_muted: settings.voice_muted,
        weather_city: settings.weather_city,
        start_with_windows: platform_win::autostart::is_enabled(),
        can_save: app.state::<engine::SettingsFile>().0.is_some(),
        clips_folder: clips::folder(&app).map(|dir| dir.display().to_string()),
        clips: clips::found(&app),
    }
}

/// Saves the choices and applies them at once.
#[tauri::command]
fn her_set(
    app: AppHandle,
    choices: HerChoices,
    file: State<'_, engine::SettingsFile>,
    engine: State<'_, engine::EngineHandle>,
) -> Result<(), String> {
    let mut settings = saved_settings(&app);
    let old_size = settings.size();
    settings.gravity = choices.gravity;
    settings.life_simulation = choices.life_simulation;
    settings.size = choices.size;
    settings.size = settings.size();
    settings.always_on_top = choices.always_on_top;
    settings.voice_muted = choices.voice_muted;
    settings.weather_city = choices.weather_city.trim().chars().take(80).collect();
    if let Some(path) = file.0.as_deref() {
        settings
            .save(path)
            .map_err(|e| format!("could not save: {e}"))?;
    }
    apply_mute(&app, settings.voice_muted);
    app.state::<OnTop>()
        .0
        .store(settings.always_on_top, Ordering::SeqCst);
    if let Some(stage) = app.get_webview_window(STAGE) {
        let _ = stage.set_always_on_top(settings.always_on_top);
        // Only when it changed: a new size makes the renderer place her again.
        if settings.size != old_size {
            let _ = stage.emit("size", settings.size);
        }
    }
    engine.set_mode(engine::Mode {
        life: settings.life_simulation,
        gravity: settings.gravity,
    })
}

#[tauri::command]
fn plans_get(engine: State<'_, engine::EngineHandle>) -> Result<plans::PlansView, String> {
    engine.plans(plans::PlanOp::View)
}

#[tauri::command]
fn plans_edit(
    op: plans::PlanOp,
    engine: State<'_, engine::EngineHandle>,
) -> Result<plans::PlansView, String> {
    engine.plans(op)
}

#[tauri::command]
fn autostart_set(enabled: bool) -> Result<(), String> {
    platform_win::autostart::set(enabled)
}

/// Forgets the stored key.
#[tauri::command]
fn ai_key_forget(engine: State<'_, engine::EngineHandle>) -> Result<(), String> {
    platform_win::credential::delete(provider::settings::KEY_NAME).map_err(|e| e.to_string())?;
    engine.reconfigure()
}

/// What she remembers, for the memory browser.
#[tauri::command]
fn memory_get(engine: State<'_, engine::EngineHandle>) -> Result<engine::MemoryView, String> {
    engine.memory(engine::MemoryOp::View)
}

/// Changes her memory: `forget` and `restore` act on one fact (`id`), `forgetAll` on everything, `unlock` opens a
/// locked memory with the recovery `key`, and `recoveryKey` asks to see that key.
#[tauri::command]
fn memory_edit(
    action: String,
    id: Option<u64>,
    key: Option<String>,
    engine: State<'_, engine::EngineHandle>,
) -> Result<engine::MemoryView, String> {
    let op = match (action.as_str(), id) {
        ("forget", Some(id)) => engine::MemoryOp::Forget(id),
        ("restore", Some(id)) => engine::MemoryOp::Restore(id),
        ("forgetAll", _) => engine::MemoryOp::ForgetAll,
        ("recoveryKey", _) => engine::MemoryOp::RecoveryKey,
        ("unlock", _) => engine::MemoryOp::Unlock(key.unwrap_or_default()),
        _ => return Err(format!("unknown memory action '{action}'")),
    };
    engine.memory(op)
}

/// Switches "remember what we talk about" on or off. It is saved with the other settings.
#[tauri::command]
fn memory_set_enabled(
    enabled: bool,
    file: State<'_, engine::SettingsFile>,
    engine: State<'_, engine::EngineHandle>,
) -> Result<engine::MemoryView, String> {
    let path = file
        .0
        .as_deref()
        .ok_or("this run has no place to save settings")?;
    let mut settings = provider::settings::Settings::load(path);
    settings.remember = enabled;
    settings
        .save(path)
        .map_err(|e| format!("could not save: {e}"))?;
    engine.reconfigure()?;
    // The engine handles commands in order, so this view is taken after the switch has been applied.
    engine.memory(engine::MemoryOp::View)
}

/// The chat window's footer: is an AI connected, and how much of the budget is used.
#[tauri::command]
fn ai_status(engine: State<'_, engine::EngineHandle>) -> Result<engine::AiView, String> {
    engine.ai_status()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RendererOptions {
    floor_margin_px: f64,
    debug: bool,
    quality: Option<String>,
    size: f64,
}

/// Start-up options for the renderer, taken from `COMPANION_DEBUG=1` and `COMPANION_QUALITY=low|medium|high`.
#[tauri::command]
fn renderer_options(app: AppHandle) -> RendererOptions {
    RendererOptions {
        size: saved_settings(&app).size(),
        floor_margin_px: FLOOR_MARGIN_PX,
        debug: std::env::var_os("COMPANION_DEBUG").is_some(),
        quality: std::env::var("COMPANION_QUALITY").ok(),
    }
}

/// Lets the renderer print to the terminal that started the app (errors would otherwise be invisible, because
/// the Stage window has no developer tools in normal use).
#[tauri::command]
fn renderer_log(message: String) {
    eprintln!("[renderer] {message}");
}

/// Reads the development model from `assets-local/model.vrm` (or `COMPANION_MODEL`) as raw bytes.
/// The renderer falls back to a placeholder figure when this fails.
#[tauri::command]
fn read_dev_model() -> Result<Response, String> {
    // Your own model wins; otherwise the free one that comes with her.
    let Some(path) = find_dev_model() else {
        return Ok(Response::new(DEFAULT_MODEL.to_vec()));
    };
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(Response::new(bytes))
}

/// See docs/measurements/asset-ledger.md for where it is from and what its license allows.
const DEFAULT_MODEL: &[u8] = include_bytes!("../../../../characters/default-maid/model.vrm");

fn find_dev_model() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("COMPANION_MODEL") {
        return Some(PathBuf::from(explicit));
    }
    // Walk up from the working directory and from the executable until `assets-local/model.vrm` appears.
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    for start in starts.into_iter().flatten() {
        for dir in start.ancestors() {
            let candidate = dir.join("assets-local").join("model.vrm");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

// ---- window setup ------------------------------------------------------------------------------------

fn create_stage(app: &AppHandle) -> Result<WebviewWindow, Box<dyn std::error::Error>> {
    let monitor = app.primary_monitor()?.ok_or("no primary monitor")?;
    let position = *monitor.position();
    let size = *monitor.size();

    let window = WebviewWindowBuilder::new(app, STAGE, WebviewUrl::App("index.html".into()))
        .title("Stage")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(app.state::<OnTop>().0.load(Ordering::SeqCst))
        .skip_taskbar(true)
        .resizable(false)
        .focusable(false)
        .visible(false) // shown by `stage_ready` once the first frame exists
        .build()?;

    window.set_position(PhysicalPosition::new(position.x, position.y))?;
    // One pixel short of the monitor height. A borderless window that exactly covers a monitor can be treated
    // by Windows as a full-screen app, which would hide the taskbar and make us hide ourselves.
    window.set_size(PhysicalSize::new(size.width, size.height.saturating_sub(1)))?;
    // Click-through is switched on by the cursor thread once the window is shown (some platforms cannot do it
    // for a window that is not on screen yet).
    Ok(window)
}

/// Creates the Stage window and its cursor thread. Safe to call again after `close_stage`.
fn open_stage(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let control = app.state::<StageControl>();
    if control.is_open() {
        return Ok(());
    }
    let shared = app.state::<SharedState>().inner().clone();
    // A new window starts from scratch: no hit-map yet, no first frame yet.
    *lock(&shared) = Shared::default();
    let window = create_stage(app)?;
    let alive = Arc::new(AtomicBool::new(true));
    *control.alive.lock().unwrap_or_else(|p| p.into_inner()) = Some(alive.clone());
    let watcher = window.clone();
    let watcher_app = app.clone();
    let watcher_alive = alive.clone();
    thread::spawn(move || perception::run(watcher, watcher_app, watcher_alive));
    thread::spawn(move || run_cursor_loop(window, shared, alive));
    if logging() {
        eprintln!("[stage] window opened");
    }
    Ok(())
}

/// Double-clicking her opens the chat. It must be `async`: creating a window from an ordinary command deadlocks on
/// Windows.
#[tauri::command]
async fn open_chat(app: AppHandle) -> Result<(), String> {
    open_companion(&app).map_err(|e| format!("cannot open the chat: {e}"))
}

/// Opens the chat window, or brings it to the front if it is already open.
fn open_companion(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(window) = app.get_webview_window(COMPANION) {
        let _ = window.unminimize();
        window.show()?;
        window.set_focus()?;
        return Ok(());
    }
    build_companion(app, true)
}

/// Makes the chat window. `focused` is false when it opens by itself.
fn build_companion(app: &AppHandle, focused: bool) -> Result<(), Box<dyn std::error::Error>> {
    // An ordinary window (frame, taskbar button, normal focus), unlike the Stage. Closing it only closes the
    // chat; she carries on living.
    WebviewWindowBuilder::new(app, COMPANION, WebviewUrl::App("companion.html".into()))
        .title("Chat")
        .focused(focused)
        .inner_size(380.0, 520.0)
        .min_inner_size(300.0, 300.0)
        .resizable(true)
        .build()?;
    if logging() {
        eprintln!("[companion] chat window opened");
    }
    Ok(())
}

/// Destroys the Stage window. The engine keeps running.
fn close_stage(app: &AppHandle) {
    let control = app.state::<StageControl>();
    if let Some(alive) = control
        .alive
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take()
    {
        alive.store(false, Ordering::SeqCst);
    }
    if let Some(window) = app.get_webview_window(STAGE) {
        let _ = window.destroy();
    }
    if logging() {
        eprintln!("[stage] window closed; the engine keeps running");
    }
}

fn add_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // The Stage has no taskbar button and no frame, so the tray menu is the way to hide it or quit.
    let chat = MenuItem::with_id(app, "chat", "Chat\u{2026}", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Hide Stage", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Companion", true, None::<&str>)?;
    let muted = saved_settings(app).voice_muted;
    let mute = CheckMenuItem::with_id(app, "mute", "Mute voice", true, muted, None::<&str>)?;
    app.manage(MuteItem(mute.clone()));
    let menu = Menu::with_items(app, &[&chat, &toggle, &mute, &quit])?;
    let toggle_item = toggle.clone();
    let mut builder = TrayIconBuilder::new()
        .tooltip("Desktop Companion")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "quit" => app.exit(0),
            "chat" => {
                if let Err(e) = open_companion(app) {
                    eprintln!("could not open the chat window: {e}");
                }
            }
            "mute" => {
                let mut settings = saved_settings(app);
                settings.voice_muted = !settings.voice_muted;
                if let Some(path) = app.state::<engine::SettingsFile>().0.as_deref()
                    && let Err(e) = settings.save(path)
                {
                    eprintln!("could not save the mute choice: {e}");
                }
                apply_mute(app, settings.voice_muted);
                // An open settings panel reads the choices again.
                let _ = app.emit("her-changed", ());
            }
            "toggle" => {
                if toggle_stage(app) {
                    let _ = toggle_item.set_text("Hide Stage");
                } else {
                    let _ = toggle_item.set_text("Show Stage");
                }
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Shows the Stage if it is closed, closes it if it is open. Returns true when the Stage is open afterwards.
fn toggle_stage(app: &AppHandle) -> bool {
    if app.state::<StageControl>().is_open() {
        close_stage(app);
        false
    } else if let Err(e) = open_stage(app) {
        eprintln!("could not open the Stage: {e}");
        false
    } else {
        true
    }
}

// ---- the cursor thread -------------------------------------------------------------------------------

/// Window origin and scale, cached because asking for them hops to the UI thread.
struct WindowGeometry {
    origin_x: f64,
    origin_y: f64,
    scale: f64,
}

fn read_geometry(window: &WebviewWindow) -> WindowGeometry {
    let origin = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(0, 0));
    WindowGeometry {
        origin_x: f64::from(origin.x),
        origin_y: f64::from(origin.y),
        scale: window.scale_factor().unwrap_or(1.0),
    }
}

fn global_cursor(window: &WebviewWindow) -> Option<(f64, f64)> {
    if let Some((x, y)) = platform_win::cursor_position() {
        return Some((f64::from(x), f64::from(y)));
    }
    // Fallback for non-Windows development machines.
    window.cursor_position().ok().map(|p| (p.x, p.y))
}

fn run_cursor_loop(window: WebviewWindow, shared: SharedState, alive: Arc<AtomicBool>) {
    let started = Instant::now();
    let mut click = ClickThrough::new();
    let mut geometry = read_geometry(&window);
    let mut last_slow_check = Instant::now();
    let mut last_emit = Instant::now();
    let mut last_sent: Option<(f64, f64)> = None;
    let mut hidden = false;
    let mut click_through_initialized = false;

    while alive.load(Ordering::SeqCst) {
        let now = Instant::now();

        // Once a second: geometry (monitor changes), full-screen check, re-assert always-on-top.
        if now.duration_since(last_slow_check) >= Duration::from_secs(1) {
            last_slow_check = now;
            geometry = read_geometry(&window);
            let hide = should_hide(platform_win::foreground_state());
            if hide != hidden {
                hidden = hide;
                window.state::<Fullscreen>().0.store(hide, Ordering::SeqCst);
                apply_visibility(&window, &shared, hidden);
            }
            if !hidden && window.state::<OnTop>().0.load(Ordering::SeqCst) {
                let _ = window.set_always_on_top(true);
            }
        }
        if hidden {
            thread::sleep(Duration::from_millis(500));
            continue;
        }

        if !click_through_initialized {
            if !lock(&shared).ready {
                thread::sleep(Duration::from_millis(30));
                continue;
            }
            // First frame is up: start in pass-through so the window never steals clicks it does not need.
            if let Err(e) = window.set_ignore_cursor_events(true) {
                eprintln!("could not enable click-through: {e}");
            }
            click_through_initialized = true;
        }

        let Some((cx, cy)) = global_cursor(&window) else {
            thread::sleep(Duration::from_millis(100));
            continue;
        };
        let x = (cx - geometry.origin_x) / geometry.scale;
        let y = (cy - geometry.origin_y) / geometry.scale;

        let (over_her, distance) = {
            let shared = lock(&shared);
            (shared.hit_map.contains(x, y), shared.hit_map.distance(x, y))
        };
        let button_down = platform_win::any_mouse_button_down();
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        if let Some(ignore) = click.update(elapsed_ms, over_her, button_down) {
            if logging() {
                eprintln!(
                    "[stage] click-through {} (mode {:?})",
                    if ignore { "ON" } else { "OFF" },
                    click.mode()
                );
            }
            if let Err(e) = window.set_ignore_cursor_events(ignore) {
                eprintln!("could not change click-through: {e}");
            }
        }

        // Stream the position for gaze, at most about 60 times a second and only when it moved.
        let moved = last_sent != Some((x, y));
        if moved && now.duration_since(last_emit) >= Duration::from_millis(16) {
            last_emit = now;
            last_sent = Some((x, y));
            let _ = window.emit("cursor", CursorEvent { x, y });
        }

        thread::sleep(Duration::from_millis(sample_interval_ms(
            distance,
            click.mode(),
            false,
        )));
    }
}

fn apply_visibility(window: &WebviewWindow, shared: &SharedState, hide: bool) {
    let ready = {
        let mut shared = lock(shared);
        shared.hidden = hide;
        shared.ready
    };
    // Tell the renderer first so it can stop drawing before the window disappears.
    if logging() {
        eprintln!(
            "[stage] full-screen app {}; window {}",
            if hide { "in front" } else { "gone" },
            if hide { "hidden" } else { "shown" }
        );
    }
    let _ = window.emit("visibility", VisibilityEvent { visible: !hide });
    if hide {
        let _ = window.hide();
    } else if ready {
        let _ = window.show();
    }
}

fn main() {
    let shared: SharedState = Arc::new(Mutex::new(Shared::default()));

    let app = tauri::Builder::default()
        .manage(shared)
        .manage(StageControl::default())
        .manage(perception::SurfacesState::default())
        .manage(listen::Listening::default())
        // Closing the chat window must never leave the microphone open.
        .on_window_event(|window, event| {
            if window.label() == COMPANION && matches!(event, tauri::WindowEvent::Destroyed) {
                listen::cancel(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            set_hit_shapes,
            stage_ready,
            read_dev_model,
            renderer_log,
            renderer_options,
            engine_attach,
            engine_body_event,
            chat_send,
            listen::listen_start,
            listen::listen_stop,
            ai_status,
            ai_settings_get,
            her_get,
            her_set,
            autostart_set,
            plans_get,
            plans_edit,
            clips::list_animations,
            clips::read_animation,
            memory_get,
            memory_edit,
            memory_set_enabled,
            ai_settings_save,
            ai_key_forget,
            get_surfaces,
            open_chat
        ])
        .setup(move |app| {
            let handle = app.handle();
            // The voice exists before the engine, which speaks through it. It stays muted until the engine has set
            // up the settings file and the saved choice can be read below.
            app.manage(voice::spawn(handle.clone(), true));
            // The engine starts first and lives for the whole run, with or without a window.
            let engine = engine::spawn(handle.clone())?;
            app.manage(engine);
            app.manage(Fullscreen(AtomicBool::new(false)));
            app.state::<voice::Voice>()
                .set_muted(saved_settings(handle).voice_muted);
            // Something is due: bring up the chat, where "done" and "snooze" are, without taking the keyboard from
            // what the user is doing, and never over a full-screen app.
            let for_due = handle.clone();
            handle.listen("plans-due", move |_| {
                let app = for_due.clone();
                // Not on this thread: the engine thread sent the event, and making a window waits for the main one.
                std::thread::spawn(move || {
                    if !app.state::<Fullscreen>().0.load(Ordering::SeqCst)
                        && app.get_webview_window(COMPANION).is_none()
                        && let Err(e) = build_companion(&app, false)
                    {
                        eprintln!("could not open the chat window: {e}");
                    }
                });
            });
            app.manage(OnTop(AtomicBool::new(saved_settings(handle).always_on_top)));
            // Made at once, so there is somewhere to drop clips.
            if let Some(dir) = clips::folder(handle)
                && let Err(e) = std::fs::create_dir_all(&dir)
            {
                eprintln!("warning: cannot make {}: {e}", dir.display());
            }
            // Made at once, so there is somewhere to put the speech files.
            if let Some(dir) = listen::folder(handle)
                && let Err(e) = std::fs::create_dir_all(&dir)
            {
                eprintln!("warning: cannot make {}: {e}", dir.display());
            }
            open_stage(handle)?;
            talk_key::register(handle)?;
            if let Err(e) = add_tray(handle) {
                eprintln!("warning: no tray icon, use Task Manager or COMPANION_AUTOQUIT_SECS to exit: {e}");
            }

            selftest::spawn(handle);

            // For smoke tests and first-run checks: exit by itself after N seconds.
            if let Some(secs) = std::env::var("COMPANION_AUTOQUIT_SECS").ok().and_then(|s| s.parse().ok()) {
                let quit_handle = handle.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs(secs));
                    quit_handle.exit(0);
                });
            }
            // For smoke tests and first-run checks: open the chat window straight away.
            if std::env::var_os("COMPANION_OPEN_CHAT").is_some() {
                open_companion(handle)?;
            }
            // For smoke tests: hide and show the Stage every N seconds, as the tray item would.
            if let Some(secs) = std::env::var("COMPANION_TOGGLE_STAGE_SECS").ok().and_then(|s| s.parse().ok()) {
                let toggle_handle = handle.clone();
                thread::spawn(move || {
                    loop {
                        thread::sleep(Duration::from_secs(secs));
                        toggle_stage(&toggle_handle);
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the Stage");

    app.run(|app, event| {
        // Quitting for real: save her life first.
        if let RunEvent::Exit = event {
            app.state::<engine::EngineHandle>().shutdown();
            return;
        }
        // Closing the last window would normally end the program. She should keep living, so that is refused;
        // only an explicit quit (code is Some) goes through.
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}
