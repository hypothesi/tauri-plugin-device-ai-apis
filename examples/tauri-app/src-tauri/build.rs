use std::path::Path;
use std::process::Command;

fn main() {
    tauri_build::build();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    // The device-ai-apis plugin links Swift code (for FoundationModels LLM support).
    // Swift runtime dylibs use @rpath install names, so we must add the toolchain's
    // Swift lib directory to the binary's rpath. This cannot be set from a library
    // crate's build.rs (cargo:rustc-link-arg doesn't propagate from rlibs).
    if let Ok(output) = Command::new("xcrun")
        .args(["--toolchain", "default", "--find", "swiftc"])
        .output()
        && output.status.success()
    {
        let swiftc = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let swift_lib = Path::new(&swiftc)
            .parent()
            .and_then(Path::parent)
            .map(|toolchain| toolchain.join("lib/swift/macosx"));

        if let Some(swift_lib) = swift_lib.filter(|path| path.exists()) {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", swift_lib.display());
        }
    }

    // Also add /usr/lib/swift as fallback rpath
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
