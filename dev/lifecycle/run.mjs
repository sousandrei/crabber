import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";

const project = `crabber-test-${randomUUID()}`;
const compose = (...args) =>
  execFileSync(
    "docker",
    ["compose", "-p", project, "-f", "compose.yaml", "-f", "dev/lifecycle/compose.yaml", ...args],
    { stdio: "inherit" },
  );
const run = (stage) => compose("exec", "-T", "fixture", "bun", "lifecycle/check.mjs", stage);

try {
  compose("build", "prepare", "configure", "fixture");
  compose("up", "-d", "--no-build", "--wait", "--wait-timeout", "180", "crabber", "preset", "seed");
  compose(
    "exec",
    "-T",
    "jellyfin",
    "/usr/lib/jellyfin-ffmpeg/ffmpeg",
    "-loglevel",
    "error",
    "-f",
    "lavfi",
    "-i",
    "testsrc2=size=1920x1080:rate=24",
    "-t",
    "12",
    "-c:v",
    "mpeg4",
    "-b:v",
    "5M",
    "/seed/Crabber.Fixture.2024.1080p.WEB-DL.mkv",
  );
  compose("up", "-d", "--no-deps", "--no-build", "fixture");
  run("setup");
  compose("restart", "crabber", "preset");
  run("transfer");
} finally {
  compose("down", "--volumes", "--rmi", "local");
}
