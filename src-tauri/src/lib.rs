use rand::Rng;
use rdev::{listen, Event, EventType, Key};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub enabled: bool,
    pub pack: String,
    pub volume: f32,
    pub sensitivity: f32,
    pub keyup_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            pack: "thock".to_string(),
            volume: 0.85,
            sensitivity: 0.65,
            keyup_enabled: true,
        }
    }
}

#[derive(Clone, Serialize)]
struct KeyVisualEvent {
    key: String,
    velocity: f32,
    layer: String,
    pressed: bool,
}

struct PackBuffers {
    soft: Arc<[u8]>,
    mid: Arc<[u8]>,
    hard: Arc<[u8]>,
    space: Arc<[u8]>,
    enter: Arc<[u8]>,
    keyup: Arc<[u8]>,
}

struct AudioEngine {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    packs: HashMap<String, PackBuffers>,
}

// rodio::OutputStream is not Send by default on some platforms, so we wrap audio playback
// on a dedicated audio worker thread via std::sync::mpsc.
enum AudioCmd {
    Play {
        pack: String,
        layer: String,
        volume: f32,
        pitch: f32,
    },
}

struct SharedState {
    settings: Mutex<AppSettings>,
    audio_tx: std::sync::mpsc::Sender<AudioCmd>,
}

fn load_wav_bytes(path: &Path) -> Arc<[u8]> {
    std::fs::read(path)
        .unwrap_or_default()
        .into_boxed_slice()
        .into()
}

fn resolve_sounds_dir(app: &AppHandle) -> PathBuf {
    if let Ok(res_dir) = app.path().resource_dir() {
        let candidate = res_dir.join("sounds");
        if candidate.exists() {
            return candidate;
        }
    }
    PathBuf::from("sounds")
}

fn load_all_packs(sounds_dir: &Path) -> HashMap<String, PackBuffers> {
    let mut map = HashMap::new();
    for name in ["thock", "cream", "tactile"] {
        let dir = sounds_dir.join(name);
        if dir.exists() {
            map.insert(
                name.to_string(),
                PackBuffers {
                    soft: load_wav_bytes(&dir.join("soft.wav")),
                    mid: load_wav_bytes(&dir.join("mid.wav")),
                    hard: load_wav_bytes(&dir.join("hard.wav")),
                    space: load_wav_bytes(&dir.join("space.wav")),
                    enter: load_wav_bytes(&dir.join("enter.wav")),
                    keyup: load_wav_bytes(&dir.join("keyup.wav")),
                },
            );
        }
    }
    map
}

fn spawn_audio_thread(sounds_dir: PathBuf) -> std::sync::mpsc::Sender<AudioCmd> {
    let (tx, rx) = std::sync::mpsc::channel::<AudioCmd>();
    std::thread::spawn(move || {
        let Ok((_stream, handle)) = OutputStream::try_default() else {
            eprintln!("Failed to open default audio output stream");
            return;
        };
        let packs = load_all_packs(&sounds_dir);
        let engine = AudioEngine {
            _stream,
            handle,
            packs,
        };

        while let Ok(cmd) = rx.recv() {
            match cmd {
                AudioCmd::Play {
                    pack,
                    layer,
                    volume,
                    pitch,
                } => {
                    if let Some(p) = engine.packs.get(&pack) {
                        let bytes = match layer.as_str() {
                            "soft" => &p.soft,
                            "mid" => &p.mid,
                            "hard" => &p.hard,
                            "space" => &p.space,
                            "enter" => &p.enter,
                            "keyup" => &p.keyup,
                            _ => &p.mid,
                        };
                        if bytes.is_empty() {
                            continue;
                        }
                        if let Ok(decoder) = Decoder::new(Cursor::new(bytes.clone())) {
                            if let Ok(sink) = Sink::try_new(&engine.handle) {
                                sink.set_volume(volume.clamp(0.0, 1.5));
                                sink.append(decoder.speed(pitch));
                                sink.detach();
                            }
                        }
                    }
                }
            }
        }
    });
    tx
}

fn key_to_label(key: Key) -> String {
    match key {
        Key::Space => "Space".to_string(),
        Key::Return => "Enter".to_string(),
        Key::Backspace => "Backspace".to_string(),
        Key::Tab => "Tab".to_string(),
        Key::Escape => "Esc".to_string(),
        Key::ShiftLeft | Key::ShiftRight => "Shift".to_string(),
        Key::ControlLeft | Key::ControlRight => "Ctrl".to_string(),
        Key::Alt | Key::AltGr => "Alt".to_string(),
        Key::MetaLeft | Key::MetaRight => "Cmd".to_string(),
        Key::CapsLock => "Caps".to_string(),
        _ => format!("{:?}", key).replace("Key", ""),
    }
}

fn start_global_key_listener(app: AppHandle, state: Arc<SharedState>) {
    std::thread::spawn(move || {
        let mut held_keys: HashSet<Key> = HashSet::new();
        let mut last_press = Instant::now();
        let mut rng = rand::thread_rng();

        let callback = move |event: Event| {
            let settings = state.settings.lock().unwrap().clone();
            if !settings.enabled {
                return;
            }

            match event.event_type {
                EventType::KeyPress(key) => {
                    // Ignore OS auto-repeat while key is held down
                    if !held_keys.insert(key) {
                        return;
                    }

                    let now = Instant::now();
                    let iki_ms = now.duration_since(last_press).as_secs_f32() * 1000.0;
                    last_press = now;

                    // Map inter-keystroke interval + sensitivity to velocity [0.25 .. 1.0]
                    // Fast punchy typing (~50-120ms IKI) yields higher velocity; gentle slow taps yield lower velocity
                    let speed_factor = (1.0 - ((iki_ms - 55.0) / 320.0)).clamp(0.0, 1.0);
                    let jitter: f32 = rng.gen_range(-0.08..0.08);
                    let raw_vel = 0.30 + speed_factor * (0.45 + 0.25 * settings.sensitivity) + jitter;
                    let velocity = raw_vel.clamp(0.20, 1.0);

                    let layer = match key {
                        Key::Space => "space",
                        Key::Return => "enter",
                        _ if velocity < 0.48 => "soft",
                        _ if velocity < 0.78 => "mid",
                        _ => "hard",
                    };

                    let pitch = rng.gen_range(0.97..1.03);
                    let gain = settings.volume * (0.55 + 0.45 * velocity);

                    let _ = state.audio_tx.send(AudioCmd::Play {
                        pack: settings.pack,
                        layer: layer.to_string(),
                        volume: gain,
                        pitch,
                    });

                    let _ = app.emit(
                        "key-event",
                        KeyVisualEvent {
                            key: key_to_label(key),
                            velocity,
                            layer: layer.to_string(),
                            pressed: true,
                        },
                    );
                }
                EventType::KeyRelease(key) => {
                    held_keys.remove(&key);
                    if settings.keyup_enabled {
                        let pitch = rng.gen_range(0.96..1.04);
                        let _ = state.audio_tx.send(AudioCmd::Play {
                            pack: settings.pack,
                            layer: "keyup".to_string(),
                            volume: settings.volume * 0.42,
                            pitch,
                        });
                    }
                    let _ = app.emit(
                        "key-event",
                        KeyVisualEvent {
                            key: key_to_label(key),
                            velocity: 0.0,
                            layer: "keyup".to_string(),
                            pressed: false,
                        },
                    );
                }
                _ => {}
            }
        };

        if let Err(err) = listen(callback) {
            eprintln!("rdev global keyboard listener error: {:?}", err);
        }
    });
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<SharedState>>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(new_settings: AppSettings, state: State<'_, Arc<SharedState>>) -> AppSettings {
    let mut guard = state.settings.lock().unwrap();
    *guard = new_settings.clone();
    new_settings
}

#[tauri::command]
fn trigger_test_key(key: String, velocity: f32, state: State<'_, Arc<SharedState>>) {
    let settings = state.settings.lock().unwrap().clone();
    let v = velocity.clamp(0.15, 1.0);
    let layer = match key.as_str() {
        "Space" => "space",
        "Enter" => "enter",
        _ if v < 0.48 => "soft",
        _ if v < 0.78 => "mid",
        _ => "hard",
    };
    let mut rng = rand::thread_rng();
    let pitch = rng.gen_range(0.97..1.03);
    let _ = state.audio_tx.send(AudioCmd::Play {
        pack: settings.pack,
        layer: layer.to_string(),
        volume: settings.volume * (0.55 + 0.45 * v),
        pitch,
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let sounds_dir = resolve_sounds_dir(app.handle());
            let audio_tx = spawn_audio_thread(sounds_dir);
            let shared = Arc::new(SharedState {
                settings: Mutex::new(AppSettings::default()),
                audio_tx,
            });
            app.manage(shared.clone());

            start_global_key_listener(app.handle().clone(), shared.clone());

            // System Tray / Menu Bar
            let show_item = MenuItem::with_id(app, "show", "Show KeyThock", true, None::<&str>)?;
            let toggle_item = MenuItem::with_id(app, "toggle", "Mute / Unmute", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit KeyThock", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &toggle_item, &quit_item])?;

            let tray_state = shared.clone();
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "toggle" => {
                        let mut guard = tray_state.settings.lock().unwrap();
                        guard.enabled = !guard.enabled;
                        let _ = app.emit("settings-changed", guard.clone());
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            trigger_test_key
        ])
        .run(tauri::generate_context!())
        .expect("error while running KeyThock");
}
