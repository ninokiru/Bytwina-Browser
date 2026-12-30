fn main() {
    // Module C++ duy nhất của app: chỉ đọc phiên bản Windows thật cho chẩn đoán.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cc::Build::new()
            .cpp(true)
            .file("native/win_version.cpp")
            .warnings(true)
            .compile("bytwina_native");
        println!("cargo:rerun-if-changed=native/win_version.cpp");
    }
    tauri_build::build()
}
