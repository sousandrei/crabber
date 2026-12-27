use std::{fs, process::Command};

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

    println!("cargo:rerun-if-env-changed=CRABBER_PREGENERATED");
    if std::env::var_os("CRABBER_PREGENERATED").is_none() {
        generate_bindings();
    }

    embed_scalar();
}

fn generate_bindings() {
    let status = Command::new("buf")
        .arg("generate")
        .status()
        .expect("install Buf and the Rust generators listed in CONTRIBUTING.md");
    assert!(status.success(), "Buf could not generate the RPC bindings");
}

fn embed_scalar() {
    let html = scalar_api_reference::scalar_html_from_json(
        r#"{
            "url": "/openapi.json",
            "theme": "bluePlanet",
            "defaultHttpClient": "shell/curl",
            "withDefaultFonts": false,
            "agent": { "disabled": true },
            "telemetry": false
        }"#,
        Some("/docs/scalar.js"),
    )
    .expect("invalid Scalar configuration");
    let script = scalar_api_reference::get_asset("scalar.js").expect("missing Scalar bundle");

    fs::create_dir_all("generated/scalar").expect("cannot create Scalar asset directory");
    fs::write("generated/scalar/index.html", html).expect("cannot write Scalar index");
    fs::write("generated/scalar/scalar.js", script).expect("cannot write Scalar bundle");
}
