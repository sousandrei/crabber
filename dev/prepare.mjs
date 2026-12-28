import { pbkdf2Sync, randomBytes } from "node:crypto";
import { chownSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { loadAccounts, saveAccounts } from "./accounts.mjs";

function prepareMedia() {
  const uid = Number(process.env.PUID);
  const gid = Number(process.env.PGID);

  chownSync("/data", uid, gid);

  for (const folder of [
    "",
    "movies",
    "shows",
    "usenet",
    "incomplete",
    "library",
    "library/movies",
    "library/shows",
  ]) {
    const path = `/media/${folder}`;
    mkdirSync(path, { recursive: true });
    chownSync(path, uid, gid);
    // Jellyfin skips empty library roots during its initial scan. Register them
    // before the first file arrives so targeted updates can find their parent.
    if (folder.startsWith("library/")) {
      const marker = `${path}/.crabber`;
      if (!existsSync(marker)) writeFileSync(marker, "", { flag: "wx" });
    }
  }
}

function prepareTorrent(password, root) {
  const config = `${root}/qBittorrent/qBittorrent.conf`;
  if (existsSync(config)) return;

  // qBittorrent's Web UI reads a base64 salt and PBKDF2 digest on first boot.
  const salt = randomBytes(16);
  const digest = pbkdf2Sync(password, salt, 100000, 64, "sha512");
  const credentials = `${salt.toString("base64")}:${digest.toString("base64")}`;

  mkdirSync(`${root}/qBittorrent`, { recursive: true });
  const settings = String.raw`[BitTorrent]
Session\DefaultSavePath=/media/movies
Session\DHTEnabled=false
Session\LSDEnabled=false
Session\PeXEnabled=false

[Network]
PortForwardingEnabled=false

[WebUI]
Port=18080
Password_PBKDF2="@ByteArray(${credentials})"
`;
  writeFileSync(config, settings, { flag: "wx" });
}

prepareMedia();
const accounts = loadAccounts() ?? {
  jellyfin: { username: "admin", password: "crabber123" },
  qbittorrent: { username: "admin", password: "crabber123" },
};
saveAccounts(accounts);
prepareTorrent(accounts.qbittorrent.password, "/torrent");
if (process.argv[2] === "seed") prepareTorrent(accounts.qbittorrent.password, "/seed-config");
