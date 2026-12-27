import { request } from "./docker.mjs";

const server = "http://jellyfin:8096";
const identity =
  'MediaBrowser Client="Crabber integration", Device="Development", DeviceId="crabber-compose", Version="1"';

const libraries = [
  { name: "Movies", type: "movies", path: "/media/movies" },
  { name: "Series", type: "tvshows", path: "/media/shows" },
  { name: "Usenet", type: "mixed", path: "/media/usenet" },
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
    post(path, data) {
      return request(server + path, { method: "POST", headers, body: JSON.stringify(data) });
    },
  };
}

async function setup(api, account) {
  const info = await api.get("/System/Info/Public");
  if (info.StartupWizardCompleted) return;

  await api.post("/Startup/Configuration", {
    ServerName: "Crabber development",
    UICulture: "en-US",
    MetadataCountryCode: "US",
    PreferredMetadataLanguage: "en",
  });
  await api.get("/Startup/User");
  await api.post("/Startup/User", { Name: account.username, Password: account.password });
  await api.post("/Startup/RemoteAccess", { EnableRemoteAccess: true });
  await api.post("/Startup/Complete");
}

async function ensureLibraries(api) {
  const endpoint = "/Library/VirtualFolders";
  const locations = async () => (await api.get(endpoint)).flatMap((folder) => folder.Locations);
  const existing = await locations();

  for (const { name, type, path } of libraries) {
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

  const paths = await locations();
  for (const { path } of libraries) {
    if (!paths.includes(path)) throw new Error(`Missing Jellyfin library at ${path}`);
  }
}

export async function configureJellyfin(account) {
  const api = client();
  await setup(api, account);

  const response = await api.post("/Users/AuthenticateByName", {
    Username: account.username,
    Pw: account.password,
  });
  const { AccessToken } = await response.json();
  const session = client(AccessToken);

  try {
    await ensureLibraries(session);
    console.log("Jellyfin libraries ready.");
  } finally {
    await session.post("/Sessions/Logout");
  }
}
