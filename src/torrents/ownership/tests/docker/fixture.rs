use std::{process::Command, time::Duration};

use anyhow::{Context, Result, ensure};
use qbittorrent::{Client, Credentials};

pub struct Fixture {
    name: String,
    port: u16,
    pub directory: tempfile::TempDir,
    pub media: tempfile::TempDir,
    pub remote: String,
}

fn docker(args: &[&str]) -> Result<String> {
    let output = Command::new("docker").args(args).output()?;
    ensure!(
        output.status.success(),
        "docker {} failed: {}",
        args[0],
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-fv", &self.name, &format!("{}-seed", self.name)]);
        let _ = docker(&["network", "rm", &self.name]);
    }
}

impl Fixture {
    pub fn start() -> Result<Self> {
        // Docker Desktop remembers each shared host directory across restarts.
        // Share just this persistent parent. Drop only the per-run child.
        let shared = dirs::data_local_dir()
            .context("missing local data directory")?
            .join("Crabber")
            .join("docker-test-media");
        std::fs::create_dir_all(&shared)?;
        ensure!(!shared.is_symlink(), "refusing to share a symlink");
        let media = tempfile::tempdir_in(&shared)?;
        let remote = format!(
            "/data/{}",
            media.path().file_name().unwrap().to_string_lossy()
        );
        let fixture = Self {
            media,
            remote,
            port: std::net::TcpListener::bind("127.0.0.1:0")?
                .local_addr()?
                .port(),
            name: format!("crabber-{}", uuid::Uuid::now_v7()),
            directory: tempfile::tempdir()?,
        };
        let root = fixture.directory.path();
        let seed = root.join("seed/Pack");
        std::fs::create_dir_all(&seed)?;
        for (file, byte) in [("S01E01.mkv", 1), ("S01E02.mkv", 2), ("sample.mkv", 3)] {
            std::fs::write(seed.join(file), vec![byte; 16384])?;
        }
        for folder in ["incomplete", "shows"] {
            std::fs::create_dir_all(fixture.media.path().join(folder))?;
        }

        let name = &fixture.name;
        docker(&["network", "create", name])?;
        docker(&[
            "run",
            "-d",
            "--name",
            &format!("{name}-seed"),
            "--network",
            name,
            "--network-alias",
            "seed",
            "nginx:alpine",
        ])?;
        docker(&[
            "cp",
            seed.to_str().context("invalid seed path")?,
            &format!("{name}-seed:/usr/share/nginx/html/Pack"),
        ])?;
        let port = fixture.port;
        let version = std::env::var("QBIT_TEST_VERSION").unwrap_or_else(|_| "5.2.0".into());
        let mut args = vec!["run", "-d", "--name", name, "--network", name];

        // Linux bind mounts enforce numeric host ownership inside the container.
        #[cfg(target_os = "linux")]
        let (uid, gid) = {
            use std::os::unix::fs::MetadataExt;
            let owner = fixture.media.path().metadata()?;
            (
                format!("PUID={}", owner.uid()),
                format!("PGID={}", owner.gid()),
            )
        };
        #[cfg(target_os = "linux")]
        args.extend(["-e", &uid, "-e", &gid]);

        let publish = format!("127.0.0.1:{port}:{port}");
        let web = format!("WEBUI_PORT={port}");
        let mount = format!("{}:/data", shared.display());
        let image = format!("lscr.io/linuxserver/qbittorrent:{version}");
        args.extend(["-p", &publish, "-e", &web, "-v", &mount, &image]);
        docker(&args)?;
        Ok(fixture)
    }

    pub async fn client(&self) -> Result<Client> {
        let address = docker(&["port", &self.name, &format!("{}/tcp", self.port)])?;
        ensure!(address.starts_with("127.0.0.1:"), "missing loopback port");
        let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let logs = docker(&["logs", &self.name])?;
            if let Some(password) = logs.lines().find_map(|line| {
                line.split_once("temporary password is provided for this session: ")
                    .map(|(_, p)| p.trim())
            }) {
                let client = Client::new(
                    &format!("http://{address}"),
                    Credentials::Password {
                        username: "admin".into(),
                        password: password.into(),
                    },
                    &metrics,
                )?;
                if client.check().await.is_ok() {
                    return Ok(client);
                }
            }
        }
        Err(anyhow::anyhow!("qBittorrent did not become ready")).context("Docker fixture")
    }
}

// One 16 KiB piece per file. SHA-1 digests of 16 KiB of 0x01, 0x02 and 0x03.
pub fn torrent() -> Vec<u8> {
    let mut bytes = b"d4:infod5:filesld6:lengthi16384e4:pathl10:S01E01.mkveed6:lengthi16384e4:pathl10:S01E02.mkveed6:lengthi16384e4:pathl10:sample.mkveee4:name4:Pack12:piece lengthi16384e6:pieces60:".to_vec();
    bytes.extend([
        0x19, 0xe5, 0xdc, 0x34, 0xed, 0xa7, 0x9c, 0xa3, 0xee, 0x73, 0x86, 0x0b, 0x61, 0xb6, 0x61,
        0x85, 0x14, 0x9b, 0x6f, 0xb4, 0xd7, 0x4e, 0x5f, 0x7e, 0xbe, 0x52, 0xa3, 0xed, 0x46, 0x8b,
        0xa0, 0x8c, 0x5b, 0x6a, 0xef, 0xac, 0xcd, 0x1c, 0xa8, 0x8f, 0x1a, 0xec, 0x74, 0x1e, 0x96,
        0x25, 0x67, 0x5b, 0x70, 0xe8, 0x94, 0x38, 0x64, 0x0a, 0x9c, 0x2f, 0x78, 0x34, 0x77, 0xa9,
    ]);
    bytes.extend_from_slice(b"7:privatei1ee8:url-list12:http://seed/e");
    bytes
}
