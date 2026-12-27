import { readFileSync } from "node:fs";
import { ready, request } from "./docker.mjs";

const torrent = "http://qbittorrent:18080";
const usenet = "http://sabnzbd:8080";

export async function configureTorrent(credentials) {
  await ready("qBittorrent", () => request(torrent));
  const { username, password } = credentials;

  const login = await request(`${torrent}/api/v2/auth/login`, {
    method: "POST",
    headers: { Referer: torrent },
    body: new URLSearchParams({ username, password }),
  });
  const cookie = login.headers.get("set-cookie")?.split(";")[0];
  if (!cookie) throw new Error("Check the development qBittorrent credentials.");

  const headers = { Cookie: cookie, Referer: torrent };
  try {
    const version = await request(`${torrent}/api/v2/app/version`, { headers });
    console.log("qBittorrent", await version.text());

    // qBittorrent generates its own bearer tokens. Never rotate an existing key.
    const response = await request(`${torrent}/api/v2/app/preferences`, { headers });
    const { web_ui_api_key: existing } = await response.json();
    if (existing) return existing;

    const generated = await request(`${torrent}/api/v2/app/rotateAPIKey`, {
      method: "POST",
      headers,
    });
    const { apiKey } = await generated.json();
    if (!apiKey) throw new Error("qBittorrent did not issue an API key.");
    return apiKey;
  } finally {
    await request(`${torrent}/api/v2/auth/logout`, { method: "POST", headers });
  }
}

async function sabnzbd(server, key, params, headers) {
  const query = new URLSearchParams({ apikey: key, output: "json", ...params });
  const response = await request(`${server}/api?${query}`, { headers });
  return response.json();
}

async function allowServiceName(key) {
  // Before the service name is registered, SABnzbd only trusts its local hostname.
  const headers = { Host: "127.0.0.1:8080" };
  const field = { section: "misc", keyword: "host_whitelist" };
  const current = await sabnzbd(usenet, key, { ...field, mode: "get_config" }, headers);
  const names = current.config.misc.host_whitelist;
  const { hostname } = new URL(usenet);
  if (names.includes(hostname)) return;

  await sabnzbd(
    usenet,
    key,
    {
      ...field,
      mode: "set_config",
      value: [...names, hostname].join(","),
    },
    headers,
  );
}

export async function configureUsenet() {
  await ready("SABnzbd", async () => {
    const response = await fetch(usenet, { redirect: "manual", signal: AbortSignal.timeout(3000) });
    return response.status < 500;
  });

  const ini = readFileSync("/sab/sabnzbd.ini", "utf8");
  const key = ini.match(/^api_key\s*=\s*(\w+)/m)?.[1];
  if (!key) throw new Error("SABnzbd has no API key.");

  await allowServiceName(key);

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

  const demoKey = "crabber123";
  if (key !== demoKey) {
    await sabnzbd(usenet, key, {
      mode: "set_config",
      section: "misc",
      keyword: "api_key",
      value: demoKey,
    });
  }

  await checkUsenet(usenet, demoKey);
  return demoKey;
}

export async function checkUsenet(server, key) {
  const { queue } = await sabnzbd(server, key, { mode: "queue", limit: "1" });
  if (!queue?.slots) throw new Error("SABnzbd queue unavailable.");
  console.log("SABnzbd ready.");
}
