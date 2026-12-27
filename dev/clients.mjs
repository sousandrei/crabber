import { readFileSync } from "node:fs";
import { ready, request } from "./docker.mjs";

const torrent = "http://qbittorrent:18080";
const usenet = "http://sabnzbd:8080";

export async function configureTorrent(credentials) {
  await ready("qBittorrent", () => request(torrent));
  await checkTorrent(torrent, credentials);
}

export async function checkTorrent(torrent, credentials) {
  const login = await request(`${torrent}/api/v2/auth/login`, {
    method: "POST",
    headers: { Referer: torrent },
    body: new URLSearchParams(credentials),
  });
  const cookie = login.headers.get("set-cookie")?.split(";")[0];
  if (!cookie) throw new Error("Check the development qBittorrent credentials.");

  const headers = { Cookie: cookie, Referer: torrent };
  try {
    const version = await request(`${torrent}/api/v2/app/version`, { headers });
    console.log("qBittorrent", await version.text());
  } finally {
    await request(`${torrent}/api/v2/auth/logout`, { method: "POST", headers });
  }
}

async function sabnzbd(server, key, params) {
  const query = new URLSearchParams({ apikey: key, output: "json", ...params });
  // SABnzbd accepts its local hostname on a fresh install.
  const response = await request(`${server}/api?${query}`, {
    headers: { Host: "127.0.0.1:8080" },
  });
  return response.json();
}

export async function configureUsenet() {
  await ready("SABnzbd", async () => {
    const response = await fetch(usenet, { redirect: "manual", signal: AbortSignal.timeout(3000) });
    return response.status < 500;
  });

  const ini = readFileSync("/sab/sabnzbd.ini", "utf8");
  const key = ini.match(/^api_key\s*=\s*(\w+)/m)?.[1];
  if (!key) throw new Error("SABnzbd has no API key.");

  const paths = { download_dir: "/media/incomplete", complete_dir: "/media/usenet" };
  for (const [keyword, value] of Object.entries(paths)) {
    if (ini.includes(`${keyword} = ${value}`)) continue;
    const change = await sabnzbd(usenet, key, {
      mode: "set_config",
      section: "misc",
      keyword,
      value,
    });
    if (change.config?.misc?.[keyword] !== value) {
      throw new Error(`Cannot configure SABnzbd ${keyword}`);
    }
  }

  await checkUsenet(usenet, key);
  return key;
}

export async function checkUsenet(server, key) {
  const { queue } = await sabnzbd(server, key, { mode: "queue", limit: "1" });
  if (!queue?.slots) throw new Error("SABnzbd queue unavailable.");
  console.log("SABnzbd ready.");
}
