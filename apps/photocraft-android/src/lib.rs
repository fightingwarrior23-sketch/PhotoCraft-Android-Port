//! Android shell: the same `PhotocraftApp` as desktop and web, with files going
//! through the system picker (`MainActivity.java`).
#![cfg(target_os = "android")]

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use photocraft_ui_egui::theme::AppTheme;
use photocraft_ui_egui::{FileDialogRequest, PhotocraftApp, Services};
use winit::platform::android::activity::AndroidApp;

type Files = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
static INBOX: OnceLock<Files> = OnceLock::new();
static CONTEXT: OnceLock<egui::Context> = OnceLock::new();

fn inbox() -> Files {
    INBOX.get_or_init(Files::default).clone()
}

/// Called by Java for each file the user picked or sent to the app.
#[unsafe(no_mangle)]
pub extern "system" fn Java_ai_storyteller_photocraft_MainActivity_nativeOpened<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    name: JString<'a>,
    bytes: JByteArray<'a>,
) {
    let Ok(name) = env.get_string(&name).map(String::from) else { return };
    let Ok(bytes) = env.convert_byte_array(&bytes) else { return };
    inbox().lock().unwrap_or_else(PoisonError::into_inner).push((name, bytes));
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

/// Runs `f` with a JNI environment and the activity object.
fn with_activity(app: &AndroidApp, f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<()>) -> Result<(), String> {
    // SAFETY: android-activity keeps both pointers valid while the app runs.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.map_err(|e| e.to_string())?;
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    f(&mut env, &activity).map_err(|e| e.to_string())
}

fn services(android: AndroidApp) -> Services {
    let prefs = android.internal_data_path().map(|d| d.join("preferences.json"));
    let load = prefs.clone();
    let (opener, saver) = (android.clone(), android);
    Services {
        import: Some(Box::new(|name: &str, bytes: &[u8], opts: &photocraft_io::ImportOptions| {
            photocraft_io::import_with_options(name, bytes, opts).map(|r| (r.document, r.warnings)).map_err(|e| e.to_string())
        })),
        export: Some(Box::new(|doc: &photocraft_doc::Document, path: &str, settings: &photocraft_ui_egui::ExportSettings| {
            photocraft_io::export(doc, path, &settings.io_options()).map(|r| (r.bytes, r.warnings)).map_err(|e| e.to_string())
        })),
        file_dialog: Some(Box::new(move |request, _parent, reply| match request {
            // Picked files arrive later through the inbox, so the request itself is closed.
            // Filtered requests (a panel's "Load…") are not supported yet.
            FileDialogRequest::Open { extensions, .. } => {
                if extensions.is_none()
                    && let Err(e) = with_activity(&opener, |env, activity| env.call_method(activity, "openFiles", "()V", &[]).map(drop))
                {
                    log::error!("open: {e}");
                }
                reply.send(None);
            }
            FileDialogRequest::Folder { .. } => reply.send(None),
            FileDialogRequest::Save { suggested } => {
                let name = Path::new(&suggested).file_name().map_or_else(|| suggested.clone(), |n| n.to_string_lossy().into_owned());
                reply.send(Some(photocraft_ui_egui::FileDialogAnswer::SaveTo(name)));
            }
        })),
        write: Some(Box::new(move |path: &str, bytes: &[u8]| {
            let name = Path::new(path).file_name().map_or_else(|| "photocraft".into(), |n| n.to_string_lossy().into_owned());
            with_activity(&saver, |env, activity| {
                let name = env.new_string(&name)?;
                let data = env.byte_array_from_slice(bytes)?;
                env.call_method(activity, "saveFile", "(Ljava/lang/String;[B)V", &[JValue::Object(&name), JValue::Object(&data)]).map(drop)
            })
        })),
        // The user can cancel the save picker, so a write never marks the document saved.
        write_unconfirmed: true,
        inbox: Some(inbox()),
        load_prefs: Some(Box::new(move || load.as_ref().and_then(|p| std::fs::read_to_string(p).ok()))),
        save_prefs: Some(Box::new(move |text: &str| {
            let path = prefs.as_ref().ok_or("no data directory")?;
            std::fs::write(path, text).map_err(|e| e.to_string())
        })),
        ..Default::default()
    }
}

#[unsafe(no_mangle)]
fn android_main(android: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("PhotoCraft"));
    let mut options = eframe::NativeOptions { android_app: Some(android.clone()), ..Default::default() };
    photocraft_ui_egui::gpu_canvas::use_adapter_limits(&mut options.wgpu_options.wgpu_setup);
    let result = eframe::run_native(
        "PhotoCraft",
        options,
        Box::new(move |cc| {
            let _ = CONTEXT.set(cc.egui_ctx.clone());
            PhotocraftApp::setup_context(&cc.egui_ctx, AppTheme::pro());
            let mut app = PhotocraftApp::with_context(cc.egui_ctx.clone(), photocraft_engine::Session::new(), services(android));
            app.set_theme(&cc.egui_ctx, AppTheme::pro());
            if let Some(rs) = cc.wgpu_render_state.clone() {
                app.set_wgpu(rs);
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        log::error!("PhotoCraft failed to start: {e}");
    }
}
