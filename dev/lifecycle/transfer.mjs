import { Database } from "bun:sqlite";
import assert from "node:assert/strict";
import { lookup } from "node:dns/promises";
import { existsSync, readdirSync, statSync } from "node:fs";
import { configureTorrent } from "../clients.mjs";
import { ready, request } from "../docker.mjs";
import { signInJellyfin } from "../jellyfin.mjs";

const name = "Crabber.Fixture.2024.1080p.WEB-DL.mkv";
const seed = "http://seed:18080";
const client = "http://qbittorrent:18080";

function addTitle() {
  // Seed one fictional catalog record so that no metadata service is contacted.
  const db = new Database("/data/crabber.db", { readwrite: true });
  const id = Bun.randomUUIDv7();
  try {
    db.transaction(() => {
      db.run("INSERT INTO titles VALUES (?, 'movie','general',false)", [id]);
      db.run("INSERT INTO title_metadata(title_id,title,year) VALUES (?, 'Crabber Fixture',2024)", [
        id,
      ]);
    })();
  } finally {
    db.close();
  }
  return id;
}

function torrent(server, key) {
  return (method, body) =>
    request(`${server}/api/v2/${method}`, {
      method: body ? "POST" : "GET",
      headers: { Authorization: `Bearer ${key}` },
      body,
    });
}

async function startSeed(credentials) {
  const key = await configureTorrent(credentials, seed);
  const api = torrent(seed, key);
  const form = new FormData();
  const file = await request("http://fixture:8080/sample.torrent");
  form.append("torrents", await file.blob(), "sample.torrent");
  form.append("savepath", "/media");
  await api("torrents/add", form);
  await ready(
    "private seed",
    async () => (await (await api("torrents/info")).json())[0]?.progress === 1,
  );
  const { listen_port } = await (await api("app/preferences")).json();
  const { address } = await lookup("seed", { family: 4 });
  return `${address}:${listen_port}`;
}

function usage() {
  const files = new Map();
  for (const entry of readdirSync("/media", { recursive: true })) {
    try {
      const file = statSync(`/media/${entry}`);
      if (file.isFile()) files.set(file.ino, file.blocks * 512);
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
  }
  return [...files.values()].reduce((a, b) => a + b, 0);
}

export async function transfer(api, credentials, publicUrl, account) {
  const peer = await startSeed(credentials);
  const qb = torrent(client, credentials.key);
  const jobs = async () => (await qb("torrents/info")).json();
  const { session, serverId, userId } = await signInJellyfin(account);
  const movies = async () =>
    (await session.get("/Items?Recursive=true&IncludeItemTypes=Movie&Fields=Path")).Items;
  const id = addTitle();
  const title = () => api("DiscoveryService/GetTitle", { id });
  const selection = async () => (await api("SelectionService/GetSelection", { id })).selected ?? [];
  assert(!(await title()).watchUrl);
  const size = statSync(`/seed/${name}`).size;
  const initial = usage();
  let peak = 0;
  const measure = () => {
    peak = Math.max(peak, usage() - initial);
  };
  const timer = setInterval(measure, 50);
  let watch;
  try {
    const download = () => api("SelectionService/Download", { id });
    assert.equal((await download()).acquisitionIds.length, 1);
    assert(!(await download()).acquisitionIds?.length);
    await ready("qBittorrent submission", async () => (await jobs()).length === 1);
    const [{ hash }] = await jobs();
    await qb("torrents/addPeers", new URLSearchParams({ hashes: hash, peers: peer }));
    await ready("local transfer", async () => (await jobs())[0]?.progress === 1);
    await ready("Watch link", async () => {
      watch = (await title()).watchUrl;
      return !!watch;
    });
    measure();
  } finally {
    clearInterval(timer);
  }

  const [movie] = await movies();
  const link = new URL(watch);
  assert.equal(link.origin, publicUrl);
  assert.equal(link.username + link.password + link.search, "");
  assert(link.hash.startsWith("#/details?"));
  const params = new URLSearchParams(link.hash.split("?")[1]);
  assert.equal(params.get("id"), movie.Id);
  assert.equal(params.get("serverId"), serverId);
  const [{ content_path: original }] = await jobs();
  assert(original.startsWith("/media/movies/"));
  assert(movie.Path.startsWith("/media/library/movies/"));
  const a = statSync(original);
  const b = statSync(movie.Path);
  assert.notEqual(original, movie.Path);
  assert.deepEqual([a.dev, a.ino, a.size], [b.dev, b.ino, size]);
  assert(peak >= size && peak < size * 1.1);
  console.log(
    `Verified Watch and shared inode. Video ${size} bytes, peak allocated ${peak} bytes.`,
  );

  const [item] = await selection();
  assert(item.downloadId);
  assert.equal(item.requestedBy, userId);
  await api("SelectionService/Delete", { downloadId: item.downloadId, confirmedMediaIds: [id] });
  await ready(
    "removal",
    async () =>
      !(await jobs()).length &&
      !(await selection()).length &&
      !existsSync(original) &&
      !existsSync(movie.Path) &&
      !(await movies()).length,
  );
  assert(!(await title()).watchUrl);
  assert(!(await api("SelectionService/ListLibrary")).entries?.length);
  console.log("Deletion confirmed in Crabber, qBittorrent, storage and Jellyfin.");
}
