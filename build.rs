const COMMANDS: &[&str] = &[
    // Capabilities
    "get_capabilities",
    // Speech
    "speech_recognize",
    "speech_recognize_start",
    "speech_recognize_stop",
    "speech_synthesize",
    "speech_get_voices",
    // Vision
    "vision_recognize_text",
    "vision_detect_barcodes",
    "vision_detect_faces",
    "vision_classify_image",
    // Text
    "text_identify_language",
    "text_check_translation_availability",
    "text_translate",
    // LLM
    "llm_check_availability",
    "llm_get_model_info",
    "llm_generate",
    "llm_generate_stream",
    "llm_create_session",
    "llm_session_send",
    "llm_session_send_stream",
    "llm_destroy_session",
    "llm_summarize",
    "llm_rewrite",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();

    // device-ai links Swift code on macOS. With a deployment target below macOS 12 the
    // linker records the Swift concurrency runtime as `@rpath/libswift_Concurrency.dylib`,
    // and a link argument from a dependency's build script does not reach this crate, so
    // the plugin's own test binaries need the system Swift directory in their rpath.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
}
