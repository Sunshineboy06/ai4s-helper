use std::io::Write;

// Group equal byte positions of the floating-point weights before lossless
// compression. The result stays inside the executable, including offline builds.
fn pack_model() {
    let path = "models/captcha/kaptcha.onnx";
    println!("cargo:rerun-if-changed={path}");
    let bytes = std::fs::read(path).expect("read embedded model");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let file = std::fs::File::create(out.join("model.z")).expect("create packed model");
    let mut writer = flate2::write::ZlibEncoder::new(file, flate2::Compression::default());
    for lane in 0..4 {
        let data: Vec<_> = bytes.iter().skip(lane).step_by(4).copied().collect();
        writer.write_all(&data).expect("compress model");
    }
    writer.finish().expect("finish model");
    println!("cargo:rustc-env=MODEL_SIZE={}", bytes.len());
}

fn main() {
    pack_model();
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "get_status",
                "get_daily_quota",
                "open_login_window",
                "ocr_captcha",
                "remember_cas_credentials",
                "report_login_state",
                "open_platform_window",
                "open_external_url",
                "check_update",
                "download_update",
                "install_update",
                "create_desktop_shortcut",
                "set_manual_cookie",
                "check_session_now",
                "test_api_key",
                "test_saved_api_key",
                "get_saved_api_key",
                "mark_shortcut_prompted",
                "set_remember_cas",
                "save_cas_credentials",
                "clear_cas_credentials",
                "clear_synced_key",
                "update_settings",
                "logout_session",
                "clear_logs",
            ]),
        ),
    )
    .expect("failed to run tauri-build")
}
