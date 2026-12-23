use std::{env, fs, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_summarizer();
    }
    tauri_build::build()
}

/// Chương trình tóm tắt viết bằng Swift vì framework của Apple chỉ có cho Swift.
/// Tauri đóng gói và ký nó cùng app (`externalBin`).
fn build_summarizer() {
    let source = "summarizer/main.swift";
    println!("cargo:rerun-if-changed={source}");
    let triple = env::var("TARGET").unwrap();
    let arch = if triple.starts_with("aarch64") { "arm64" } else { "x86_64" };
    fs::create_dir_all("binaries").unwrap();
    let status = Command::new("xcrun")
        .args(["swiftc", "-O", "-target", &format!("{arch}-apple-macos26.0"), "-o"])
        .args([&format!("binaries/summarize-{triple}"), source])
        .status()
        .expect("không chạy được xcrun");
    assert!(status.success(), "cần Xcode 26 trở lên để dịch {source}");
}
