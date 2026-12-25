use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=migrations");
    for input in ["proto", "buf.yaml", "buf.gen.yaml"] {
        println!("cargo:rerun-if-changed={input}");
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let status = Command::new("buf")
        .args(["generate", "--output"])
        .arg(&output)
        .status()
        .expect("install Buf and the Rust generators listed in CONTRIBUTING.md");
    assert!(status.success(), "Buf could not generate the RPC bindings");

    // Load the generated module trees as files so their inner attributes remain valid.
    fs::write(
        output.join("bindings.rs"),
        r#"
        #[allow(clippy::all, clippy::pedantic)]
        #[path = "generated/messages/mod.rs"]
        pub mod messages;
        #[allow(clippy::all, clippy::pedantic)]
        #[path = "generated/services/mod.rs"]
        pub mod services;
        "#,
    )
    .expect("cannot write RPC module declarations");
}
