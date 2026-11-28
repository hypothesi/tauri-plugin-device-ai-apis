fn main() {
    // Set only when a Swift bridge compiled and is linked. Without it, the module that uses
    // the bridge falls back to reporting its feature unavailable.
    println!("cargo::rustc-check-cfg=cfg(has_llm_bridge)");
    println!("cargo::rustc-check-cfg=cfg(has_translation_bridge)");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        #[cfg(target_os = "macos")]
        macos::init();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{path::Path, process::Command};

    /// When set to `1`, a Swift bridge that fails to compile fails the build instead of
    /// producing a library without its feature.
    const REQUIRE_BRIDGE_ENV: &str = "DEVICE_AI_REQUIRE_SWIFT_BRIDGE";

    /// A Swift source compiled into its own static library when its Cargo feature is on.
    struct Bridge {
        cargo_feature_env: &'static str,
        name: &'static str,
        framework: &'static str,
        cfg: &'static str,
    }

    const BRIDGES: [Bridge; 2] = [
        Bridge {
            cargo_feature_env: "CARGO_FEATURE_LLM",
            name: "llm_bridge",
            framework: "FoundationModels",
            cfg: "has_llm_bridge",
        },
        Bridge {
            cargo_feature_env: "CARGO_FEATURE_TRANSLATION",
            name: "translation_bridge",
            framework: "Translation",
            cfg: "has_translation_bridge",
        },
    ];

    pub fn init() {
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rerun-if-env-changed={REQUIRE_BRIDGE_ENV}");

        let mut linked_any = false;
        for bridge in BRIDGES
            .iter()
            .filter(|bridge| std::env::var_os(bridge.cargo_feature_env).is_some())
        {
            match compile_swift_bridge(bridge.name) {
                Ok(()) => {
                    println!("cargo:rustc-link-lib=framework={}", bridge.framework);
                    println!("cargo:rustc-cfg={}", bridge.cfg);
                    linked_any = true;
                }
                Err(message) => {
                    if std::env::var(REQUIRE_BRIDGE_ENV).as_deref() == Ok("1") {
                        panic!(
                            "{REQUIRE_BRIDGE_ENV}=1 and the Swift bridge {} failed: {message}",
                            bridge.name
                        );
                    }
                    for line in message.lines() {
                        println!("cargo:warning={line}");
                    }
                    println!(
                        "cargo:warning={} features will report unavailable (requires the macOS 26 SDK)",
                        bridge.framework
                    );
                }
            }
        }

        if linked_any {
            link_swift_runtime();
        }
    }

    /// Compile `src/swift/<name>.swift` into the static archive `libdevice_ai_<name>.a`.
    /// Each bridge is its own Swift module, so either one can be left out.
    fn compile_swift_bridge(name: &str) -> Result<(), String> {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let source = format!("{manifest_dir}/src/swift/{name}.swift");

        println!("cargo:rerun-if-changed=src/swift/{name}.swift");

        let out_dir = std::env::var("OUT_DIR").map_err(|e| format!("OUT_DIR is not set: {e}"))?;
        let library = format!("device_ai_{name}");
        let obj_path = format!("{out_dir}/{library}.o");
        let lib_path = format!("{out_dir}/lib{library}.a");

        let target = std::env::var("TARGET").unwrap_or_default();
        let arch = if target.contains("aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let target_triple = format!("{arch}-apple-macos26.0");

        let swiftc = Command::new("swiftc")
            .arg("-c")
            .arg(&source)
            .args([
                "-module-name",
                &library,
                "-o",
                &obj_path,
                "-target",
                &target_triple,
                "-O",
                "-whole-module-optimization",
                "-parse-as-library",
            ])
            .output()
            .map_err(|e| format!("swiftc could not be run: {e}"))?;
        if !swiftc.status.success() {
            return Err(format!(
                "Swift bridge {name} compilation failed:\n{}",
                String::from_utf8_lossy(&swiftc.stderr)
            ));
        }

        let ar = Command::new("ar")
            .args(["rcs", &lib_path, &obj_path])
            .output()
            .map_err(|e| format!("ar could not be run: {e}"))?;
        if !ar.status.success() {
            return Err(format!(
                "Failed to create a static archive from the Swift object:\n{}",
                String::from_utf8_lossy(&ar.stderr)
            ));
        }

        println!("cargo:rustc-link-search=native={out_dir}");
        println!("cargo:rustc-link-lib=static={library}");
        Ok(())
    }

    /// Link the Swift runtime libraries needed for the compiled Swift object.
    fn link_swift_runtime() {
        link_swift_search_paths();
        println!("cargo:rustc-link-lib=dylib=swiftCore");
        println!("cargo:rustc-link-lib=dylib=swiftFoundation");
        println!("cargo:rustc-link-lib=dylib=swift_Concurrency");
    }

    /// Tell the linker where the Swift runtime and compatibility libraries are.
    fn link_swift_search_paths() {
        if let Some(sdk_path) = xcrun(&["--show-sdk-path", "--sdk", "macosx"]) {
            println!("cargo:rustc-link-search=native={sdk_path}/usr/lib/swift");
        }

        // The toolchain directory holds only the static `libswiftCompatibility*` archives,
        // so it needs a search path and no rpath.
        if let Some(swiftc_path) = xcrun(&["--toolchain", "default", "--find", "swiftc"]) {
            let toolchain_swift_lib = Path::new(&swiftc_path)
                .parent()
                .and_then(Path::parent)
                .map(|toolchain_dir| toolchain_dir.join("lib/swift/macosx"));

            if let Some(swift_lib) = toolchain_swift_lib.filter(|path| path.exists()) {
                println!("cargo:rustc-link-search=native={}", swift_lib.display());
            }
        }

        // Applies to this crate's own tests and examples. A binary that depends on this
        // crate must add the same rpath itself, or set a deployment target of macOS 12 or
        // newer, because Cargo does not pass link arguments on to dependents.
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }

    fn xcrun(args: &[&str]) -> Option<String> {
        let output = Command::new("xcrun").args(args).output().ok()?;

        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}
