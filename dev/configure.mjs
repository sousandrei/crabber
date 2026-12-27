import { loadAccounts, saveAccounts } from "./accounts.mjs";
import { configureTorrent, configureUsenet } from "./clients.mjs";
import { configureJellyfin } from "./jellyfin.mjs";

async function configure() {
  const accounts = loadAccounts();
  const [key] = await Promise.all([
    configureUsenet(),
    configureTorrent(accounts.qbittorrent),
    configureJellyfin(accounts.jellyfin),
  ]);

  saveAccounts({ ...accounts, sabnzbd: { key } });
  console.log("Services ready. Continue in Crabber’s setup wizard.");
}

try {
  await configure();
} catch (error) {
  // Never log a request URL with an API key in its query string.
  console.error(error.message.split("?")[0]);
  process.exitCode = 1;
}
