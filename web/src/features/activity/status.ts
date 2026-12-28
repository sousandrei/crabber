import type { DownloadProgress } from "../../api/generated/crabber/v1/download_pb";
import type { ActivityUnit } from "../../api/generated/crabber/v1/selection_pb";
import { bytes } from "../capacity/sizes";
import type { TransferState } from "./DownloadItem";

function remaining(seconds: bigint) {
  if (!seconds || seconds >= 8640000n) return;
  const minutes = Math.ceil(Number(seconds) / 60);
  if (minutes < 60) return `${minutes} min left`;
  const rest = minutes % 60;
  return `${Math.floor(minutes / 60)} hr${rest ? ` ${rest} min` : ""} left`;
}

function retry(message: string, at?: bigint) {
  if (!at || Number(at) * 1000 <= Date.now()) return message;
  const date = new Date(Number(at) * 1000);
  return `${message} · Next try ${date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`;
}

export function indexingStatus(delayed: boolean): TransferState {
  return delayed
    ? { state: "attention", message: "Downloaded, but still missing from Jellyfin." }
    : { state: "processing", stage: "Downloaded", message: "Adding to Jellyfin" };
}

export function waitingStatus(unit: ActivityUnit): TransferState {
  if (unit.completedAt !== undefined) return indexingStatus(unit.jellyfinDelayed);
  if (unit.submitted) return { state: "waiting", message: "Waiting for a client update" };
  if (unit.requiredBytes !== undefined && unit.freeBytes !== undefined)
    return {
      state: "attention",
      message: `Not enough space · ${bytes(unit.requiredBytes)} needed, ${bytes(unit.freeBytes)} free`,
    };
  const today = new Date().toISOString().slice(0, 10);
  if (unit.releaseDate && unit.releaseDate > today) {
    const date = new Date(unit.releaseDate);
    if (Number.isFinite(date.getTime()))
      return {
        state: "waiting",
        message: `Releases ${date.toLocaleDateString(undefined, { dateStyle: "long", timeZone: "UTC" })}`,
      };
  }
  if (!unit.nextAttempt || Number(unit.nextAttempt) * 1000 <= Date.now())
    return { state: "waiting", message: "Searching for a download…" };

  const message = unit.matchUnavailable
    ? "Found a match, but couldn’t start the download"
    : unit.incompleteSearch
      ? "Some indexers didn’t respond"
      : "No matching download found";
  return { state: "waiting", message: retry(message, unit.nextAttempt) };
}

// qBittorrent keeps reporting upload states long after the download finishes.
export function finished(p?: DownloadProgress) {
  return (
    !!p &&
    !p.needsReplacement &&
    p.fraction >= 1 &&
    /^(completed|uploading|(?:forced|paused|queued|stalled|stopped)up)$/i.test(p.state)
  );
}

const issues = new Map([
  ["missingfiles", "Download files are missing"],
  ["missing", "Download is missing from the client"],
  ["unverified", "Couldn’t verify the downloaded files"],
  ["invalid credentials", "Check the download client credentials"],
  ["storage unavailable", "Download storage is unavailable"],
  ["submission uncertain", "The client hasn’t confirmed this download"],
  ["error", "Download client reported an error"],
  ["failed", "Download failed"],
  ["unknown", "The client can’t determine the download state"],
]);

function swarm(p: DownloadProgress) {
  const details = [];
  if (p.availability !== undefined && p.availability >= 0) {
    // qBittorrent reports thousandths with floating-point noise.
    const percent = Math.floor(Math.round(p.availability * 1000) / 10);
    details.push(`${Math.min(percent, 100)}% available`);
  }
  if (p.seeds !== undefined) details.push(`${p.seeds} ${p.seeds === 1 ? "seeder" : "seeders"}`);
  if (p.peers !== undefined) details.push(`${p.peers} ${p.peers === 1 ? "peer" : "peers"}`);
  return details.join(" · ");
}

export function transferStatus(p: DownloadProgress | undefined, offline: boolean): TransferState {
  if (!p)
    return offline
      ? { state: "unavailable", message: "Waiting for the client to reconnect" }
      : { state: "waiting", message: "Waiting for progress" };
  const state = p.state.toLowerCase();
  const percent = Math.floor(p.fraction * 100);
  const size = p.sizeBytes ? `${bytes(p.remainingBytes)} left of ${bytes(p.sizeBytes)}` : undefined;

  if (state === "stalleddl") {
    return {
      state: "stalled",
      percent,
      size,
      message: swarm(p) || "Waiting for peers",
      alternativeAt: p.replacementAt,
      recovering: p.needsReplacement,
    };
  }
  if (p.needsReplacement)
    return {
      state: "stalled",
      percent,
      size,
      message: retry("Looking for another copy", p.nextRetryAt),
    };
  const issue = issues.get(state);
  if (issue) return { state: "attention", message: issue };
  if (finished(p)) return indexingStatus(false);

  if (state.includes("check") || state.includes("verif"))
    return { state: "processing", message: "Checking files" };
  if (state.includes("extract") || state.includes("unpack"))
    return { state: "processing", message: "Unpacking files" };
  if (state.includes("repair")) return { state: "processing", message: "Repairing files" };
  if (state.includes("moving")) return { state: "processing", message: "Moving files" };
  if (p.fraction >= 1) return { state: "processing", message: "Finishing in the download client" };
  if (state.includes("stalled"))
    return { state: "stalled", percent, size, message: retry("Waiting for peers", p.nextRetryAt) };
  if (state.includes("paused") || state.includes("stopped"))
    return { state: "waiting", message: "Paused in the download client" };
  if (state.includes("queue"))
    return { state: "waiting", message: "Queued in the download client" };
  if (state.includes("metadl")) return { state: "waiting", message: "Fetching torrent metadata" };
  return {
    state: "downloading",
    percent,
    size,
    speed: p.bytesPerSecond ? `${bytes(p.bytesPerSecond)}/s` : undefined,
    eta: remaining(p.etaSeconds),
  };
}
