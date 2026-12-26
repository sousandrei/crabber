use super::*;
use anyhow::{Context, Result, ensure};
use std::process::Command;

fn docker(args: &[&str]) -> Result<String> {
    let out = Command::new("docker").args(args).output()?;
    ensure!(
        out.status.success(),
        "docker {} failed: {}",
        args[0],
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

struct Network(String);

impl Drop for Network {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-fv", &self.0, &format!("{}-web", self.0)]);
        let _ = docker(&["network", "rm", &self.0]);
    }
}

#[tokio::test]
#[ignore = "requires Docker and Linux containers"]
async fn docker_solver_search() -> Result<()> {
    let name = format!("crabber-solver-{}", uuid::Uuid::now_v7());
    docker(&["network", "create", &name])?;
    let _network = Network(name.clone());
    let web = format!("{name}-web");
    docker(&[
        "run",
        "-d",
        "--name",
        &web,
        "--network",
        &name,
        "nginx:alpine",
    ])?;

    // Copy the fixture into the container without creating a host directory share.
    let temp = tempfile::tempdir()?;
    let page = temp.path().join("search");
    std::fs::create_dir(&page)?;
    std::fs::write(page.join("index.html"), PAGE)?;
    docker(&[
        "cp",
        page.to_str().context("fixture path")?,
        &format!("{web}:/usr/share/nginx/html/"),
    ])?;
    docker(&[
        "run",
        "-d",
        "--name",
        &name,
        "--network",
        &name,
        "-p",
        "127.0.0.1::8191",
        "ghcr.io/flaresolverr/flaresolverr:latest",
    ])?;
    let address = docker(&["port", &name, "8191/tcp"])?;
    let solver = format!("http://{address}/");
    let metrics = Metrics::register(&mut crate::metrics::registry());
    let http = crabber_http::Client::new(
        "solver_fixture",
        &solver,
        crabber_http::Limits::metadata(NonZeroU16::MIN, Duration::ZERO),
        &metrics,
    )?;
    tokio::time::timeout(Duration::from_secs(60), async {
        while http.get_bytes("/", 4096).await.is_err() {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .context("solver readiness")?;

    let provider = fixture(
        &format!("http://{web}/"),
        "login: {method: cookie}",
        json!({"cookie":"id=fixture","flaresolverr":true,"timeout":30}),
        Some(&solver),
    )?;
    let hits = provider.search(query("Fixture")).await?;
    ensure!(
        hits.len() == 1 && hits[0].title == "Fixture.S01",
        "unexpected synthetic result"
    );
    Ok(())
}
