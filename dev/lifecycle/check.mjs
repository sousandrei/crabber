import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { loadAccounts } from "../accounts.mjs";
import { ready } from "../docker.mjs";
import { transfer } from "./transfer.mjs";

const { jellyfin, qbittorrent } = loadAccounts();
const url = "http://jellyfin:8096";
const publicUrl = "http://localhost:18096";
const sessionFile = "/data/fixture-session";

function client(server, cookie = "") {
  return async (method, body = {}) => {
    const response = await fetch(`http://${server}:2722/crabber.v1.${method}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Crabber-Session": "cookie", cookie },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(30000),
    });
    const data = await response.json();
    if (!response.ok) throw new Error(`${method}: ${data.code} ${data.message}`);
    const value = response.headers.get("set-cookie");
    if (value) {
      assert(value.includes("HttpOnly") && !data.session);
      cookie = value.split(";")[0];
      if (server === "crabber") writeFileSync(sessionFile, cookie, { mode: 0o600 });
    }
    return data;
  };
}

async function setup() {
  const preset = client("preset");
  await preset("AccessService/SignIn", jellyfin);
  const state = await preset("SetupService/GetSetup");
  assert(state.complete && state.serviceAccountReady && !state.torrents && !state.usenet);
  console.log("Preconfigured Jellyfin-only setup passed.");

  const api = client("crabber");
  assert(!(await api("SetupService/GetSetup")).complete);
  await api("SetupService/ConnectJellyfin", { url, publicUrl, ...jellyfin });
  const settings = {
    media: "/media",
    qbittorrent: { url: "http://qbittorrent:18080", key: qbittorrent.key },
    sources: [{ id: "fixture", kind: "torznab", url: "http://fixture:8080/api", key: "test" }],
  };
  await assert.rejects(
    api("SetupService/CompleteSetup", { settings: { ...settings, sources: [] } }),
    /Add a torrent indexer/,
  );
  assert(!(await api("SetupService/GetSetup")).complete);
  await api("SetupService/ValidateSetup", { settings });
  await api("SetupService/CompleteSetup", { settings });
  await ready("saved setup", async () => (await api("SetupService/GetSetup")).complete);
  console.log("Interactive setup and rejected incomplete settings passed.");
}

async function verify() {
  const api = client("crabber", readFileSync(sessionFile, "utf8"));
  for (const call of [api, client("preset")]) {
    await ready("restart", async () => (await call("SetupService/GetSetup")).complete);
  }
  const { setup } = await api("SetupService/GetSettings");
  assert(setup.torrents && setup.serviceAccountReady);
  console.log("Setup and signed-in session survived restart.");
  await transfer(api, qbittorrent, publicUrl, jellyfin);
}

if (process.argv[2] === "setup") await setup();
else await verify();
