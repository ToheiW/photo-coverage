use std::path::Path;
use std::process::Command;

fn main() {
    if cfg!(target_os = "macos") {
        link_clang_runtime();
    }
    tauri_build::build()
}

/// Tauri's linker line passes `-nodefaultlibs`, so the compiler runtime that
/// defines `___isPlatformVersionAtLeast` (used by the bundled ONNX Runtime
/// CoreML code) is no longer pulled in automatically. Add it explicitly.
fn link_clang_runtime() {
    let Ok(output) = Command::new("clang").arg("--print-resource-dir").output() else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let directory = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let archive = Path::new(&directory).join("lib/darwin/libclang_rt.osx.a");
    if archive.is_file() {
        println!("cargo:rustc-link-arg={}", archive.display());
    }
}
