import { ready, request } from "./docker.mjs";

const server = "http://jellyfin:8096";
const identity =
  'MediaBrowser Client="Crabber integration", Device="Development", DeviceId="crabber-compose", Version="1"';

const libraries = [
  { name: "Movies", type: "movies", path: "/media/library/movies" },
  { name: "Series", type: "tvshows", path: "/media/library/shows" },
];

function client(token) {
  const headers = {
    Authorization: token ? `${identity}, Token="${token}"` : identity,
    "Content-Type": "application/json",
  };

  return {
    async get(path) {
      const response = await request(server + path, { headers });
      return response.json();
    },
    remove(path) {
      return request(server + path, { method: "DELETE", headers });
    },
    post(path, data) {
      return request(server + path, { method: "POST", headers, body: JSON.stringify(data) });
    },
  };
}

async function setup(api, account) {
  const info = await api.get("/System/Info/Public");
  if (info.StartupWizardCompleted) return;

  // Public server info can respond while the startup API still returns 503.
  await ready("Jellyfin startup API", () =>
    api.post("/Startup/Configuration", {
      ServerName: "Crabber development",
      UICulture: "en-US",
      MetadataCountryCode: "US",
      PreferredMetadataLanguage: "en",
    }),
  );
  await api.get("/Startup/User");
  await api.post("/Startup/User", { Name: account.username, Password: account.password });
  await api.post("/Startup/RemoteAccess", { EnableRemoteAccess: true });
  await api.post("/Startup/Complete");
}

async function ensureLibraries(api) {
  const endpoint = "/Library/VirtualFolders";
  const locations = async () => (await api.get(endpoint)).flatMap((folder) => folder.Locations);
  const folders = await api.get(endpoint);
  const existing = folders.flatMap((folder) => folder.Locations);

  for (const { name, type, path } of libraries) {
    const previous = path.replace("/library/", "/");
    const legacy = folders.find(
      (f) =>
        f.Name === name &&
        f.CollectionType === type &&
        f.Locations.includes(previous) &&
        f.Locations.every((p) => p === previous || p === path),
    );
    if (legacy) {
      if (!existing.includes(path)) {
        await api.post(`${endpoint}/Paths?refreshLibrary=false`, {
          Name: name,
          Path: path,
          PathInfo: { Path: path },
        });
      }
      const params = new URLSearchParams({ name, path: previous, refreshLibrary: "false" });
      await api.remove(`${endpoint}/Paths?${params}`);
      continue;
    }
    if (existing.includes(path)) continue;

    const params = new URLSearchParams({
      name,
      collectionType: type,
      paths: path,
      refreshLibrary: "false",
    });
    await api.post(`${endpoint}?${params}`, {
      LibraryOptions: {
        EnableRealtimeMonitor: true,
        EnableInternetProviders: false,
        PathInfos: [{ Path: path }],
      },
    });
  }

  // Unregister only the old Compose view. The client files stay on disk.
  const mixed = folders.find(
    (f) =>
      f.Name === "Usenet" &&
      f.CollectionType === "mixed" &&
      f.Locations.length === 1 &&
      f.Locations[0] === "/media/usenet",
  );
  if (mixed) await api.remove(`${endpoint}?name=Usenet&refreshLibrary=false`);
  if (mixed || libraries.some((entry) => !existing.includes(entry.path)))
    await api.post("/Library/Refresh");

  const paths = await locations();
  for (const { path } of libraries) {
    if (!paths.includes(path)) throw new Error(`Missing Jellyfin library at ${path}`);
  }
}

export async function signInJellyfin(account) {
  const response = await client().post("/Users/AuthenticateByName", {
    Username: account.username,
    Pw: account.password,
  });
  const { AccessToken, ServerId, User } = await response.json();
  return { session: client(AccessToken), serverId: ServerId, userId: User.Id };
}

export async function configureJellyfin(account) {
  await setup(client(), account);
  const { session } = await signInJellyfin(account);

  try {
    const config = await session.get("/System/Configuration");
    if (config.LibraryMonitorDelay !== 5) {
      await session.post("/System/Configuration", { ...config, LibraryMonitorDelay: 5 });
    }

    await ensureLibraries(session);
    console.log("Jellyfin libraries ready.");
  } finally {
    await session.post("/Sessions/Logout");
  }
}
