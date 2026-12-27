import { resolve } from "node:path";

// Keep live clients and deployment overrides out of the setup wizard.
const env = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => !name.toUpperCase().startsWith("CRABBER_")),
);
const host = "127.0.0.1";
const port = "12722";

function startApi() {
  const settings = {
    ...env,
    CRABBER_SERVER_HOST: host,
    CRABBER_SERVER_PORT: port,
    CRABBER_DATABASE_PATH: resolve(".local/crabber.db"),
  };
  if (process.env.CRABBER_TMDB_KEY) settings.CRABBER_TMDB_KEY = process.env.CRABBER_TMDB_KEY;

  return Bun.spawn(["cargo", "run", "--locked"], {
    env: settings,
    stdout: "inherit",
    stderr: "inherit",
  });
}

function startWeb() {
  return Bun.spawn(["bun", "run", "dev", "--port", "3001"], {
    cwd: "web",
    env: { ...env, CRABBER_API_ORIGIN: `http://${host}:${port}` },
    stdout: "inherit",
    stderr: "inherit",
  });
}

const child = process.argv[2] === "api" ? startApi() : startWeb();
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => child.kill(signal));
}
process.exitCode = await child.exited;
