//! The Android entry point, and the few things only Android itself can answer.

use jni::{JValue, JavaVM, jni_sig, jni_str, objects::JObject};
use winit::platform::android::activity::AndroidApp;

use crate::CalculatorApp;
use eframe::egui;

/// Heights in pixels of the bars drawn over the top and bottom of the window.
/// `AndroidApp::content_rect` ignores them when the app is edge to edge (Android 15 and later).
pub fn system_bars(app: &AndroidApp) -> jni::errors::Result<(i32, i32)> {
    // SAFETY: both pointers come from the running activity, which `app` keeps valid.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        // SAFETY: as above; the reference is only borrowed, never deleted.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        let window = env
            .call_method(
                &activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        let view = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        let insets = env
            .call_method(
                &view,
                jni_str!("getRootWindowInsets"),
                jni_sig!("()Landroid/view/WindowInsets;"),
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok((0, 0));
        }
        let top = env
            .call_method(&insets, jni_str!("getSystemWindowInsetTop"), jni_sig!("()I"), &[])?
            .i()?;
        let bottom = env
            .call_method(&insets, jni_str!("getSystemWindowInsetBottom"), jni_sig!("()I"), &[])?
            .i()?;
        Ok((top, bottom))
    })
}

/// Handles the back gesture: returns to the previous app and keeps the calculation.
pub fn leave(app: &AndroidApp) -> jni::errors::Result<()> {
    // SAFETY: both pointers come from the running activity, which `app` keeps valid.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        // SAFETY: as above; the reference is only borrowed, never deleted.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) };
        env.call_method(
            &activity,
            jni_str!("moveTaskToBack"),
            jni_sig!("(Z)Z"),
            &[JValue::Bool(true)],
        )?;
        Ok(())
    })
}

/// The phone's own font, which looks better than egui's. The bundled one stays as a fallback.
fn use_system_font(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read("/system/fonts/Roboto-Regular.ttf") else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("Roboto".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "Roboto".into());
    }
    ctx.set_fonts(fonts);
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Calculator"),
    );
    let options = eframe::NativeOptions {
        android_app: Some(app.clone()),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Calculator",
        options,
        Box::new(move |cc| {
            use_system_font(&cc.egui_ctx);
            let mut calculator = CalculatorApp::new(app.internal_data_path());
            calculator.android = Some(app);
            Ok(Box::new(calculator))
        }),
    );
    if let Err(e) = result {
        log::error!("could not start: {e}");
    }
}
