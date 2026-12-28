import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";

const project = `crabber-series-${randomUUID()}`;
const compose = (...args) =>
  execFileSync("docker", ["compose", "-p", project, "-f", "dev/lifecycle/series.yaml", ...args], {
    stdio: "inherit",
  });

try {
  compose("up", "--build", "--abort-on-container-exit", "--exit-code-from", "tests");
} finally {
  compose("down", "--volumes", "--rmi", "local");
}
