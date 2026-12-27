import { checkTorrent, checkUsenet } from "./clients.mjs";
import { request } from "./docker.mjs";

async function checkSetup() {
  const response = await request("http://127.0.0.1:3001/crabber.v1.SetupService/GetSetup", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: "{}",
  });
  const setup = await response.json();

  if (setup.developmentAuth || setup.databaseUnavailable || setup.storageUnavailable) {
    throw new Error("Check Crabber authentication and storage.");
  }
  console.log(setup.complete ? "Crabber configured." : "Crabber wizard available.");
}

async function checkJellyfin() {
  const response = await request("http://127.0.0.1:18096/System/Info/Public");
  const info = await response.json();
  if (!info.StartupWizardCompleted) throw new Error("Jellyfin still needs setup.");
  console.log("Jellyfin ready.");
}

try {
  const accounts = await Bun.file(".local/accounts.json").json();
  await Promise.all([
    checkSetup(),
    checkJellyfin(),
    checkTorrent("http://127.0.0.1:18080", accounts.qbittorrent),
    checkUsenet("http://127.0.0.1:18081", accounts.sabnzbd.key),
  ]);
} catch (error) {
  console.error(error.message.split("?")[0]);
  process.exitCode = 1;
}
