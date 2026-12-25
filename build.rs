use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=migrations");
    for input in [
        "proto",
        "buf.yaml",
        "buf.gen.yaml",
        "openapi.yaml",
        "generated",
    ] {
        println!("cargo:rerun-if-changed={input}");
    }

    let status = Command::new("buf")
        .arg("generate")
        .status()
        .expect("install Buf and the Rust generators listed in CONTRIBUTING.md");
    assert!(status.success(), "Buf could not generate the RPC bindings");
}
