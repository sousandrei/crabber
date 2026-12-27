import { checkUsenet } from "./clients.mjs";
import { request } from "./docker.mjs";

async function checkSetup() {
  const response = await request("http://127.0.0.1:3001/crabber.v1.SetupService/GetSetup", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: "{}",
  });
  const setup = await response.json();

  if (setup.databaseUnavailable || setup.storageUnavailable) {
    throw new Error("Check Crabber authentication and storage.");
  }
  console.log(setup.complete ? "Crabber configured." : "Crabber wizard available.");
}

async function checkJellyfin() {
  const response = await request("http://jellyfin:8096/System/Info/Public");
  const info = await response.json();
  if (!info.StartupWizardCompleted) throw new Error("Jellyfin still needs setup.");
  console.log("Jellyfin ready.");
}

async function checkTorrent(key) {
  const query = new URLSearchParams({ dirPath: "/media", mode: "dirs" });
  const response = await request(
    `http://qbittorrent:18080/api/v2/app/getDirectoryContent?${query}`,
    {
      headers: { Authorization: `Bearer ${key}` },
    },
  );

  const folders = await response.json();
  if (!folders.includes("/media/movies") || !folders.includes("/media/shows")) {
    throw new Error("qBittorrent cannot see both media folders.");
  }
  console.log("qBittorrent media folders ready.");
}

async function checkNetwork() {
  const accounts = await Bun.file("/state/accounts.json").json();
  await Promise.all([
    request("http://crabber:2722/health/ready"),
    checkJellyfin(),
    checkTorrent(accounts.qbittorrent.key),
    checkUsenet("http://sabnzbd:8080", accounts.sabnzbd.key),
  ]);
}

try {
  if (process.argv[2] === "network") await checkNetwork();
  else await checkSetup();
} catch (error) {
  console.error(error.message.split("?")[0]);
  process.exitCode = 1;
}
