import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import type { Download } from "../../api/generated/crabber/v1/download_pb";
import type { ActivityUnit, ReplacementHistory } from "../../api/generated/crabber/v1/selection_pb";
import { bytes } from "../capacity/sizes";
import { kindLabel } from "../media/MediaFacts";
import type { DownloadItemProps } from "./DownloadItem";
import { finished, indexingStatus, transferStatus, waitingStatus } from "./status";

export type Row = { key: string; units: ActivityUnit[]; item: DownloadItemProps };
const priority = {
  attention: 0,
  unavailable: 0,
  stalled: 0,
  downloading: 1,
  processing: 2,
  waiting: 3,
};

export function episodes(units: ActivityUnit[]) {
  const first = units[0];
  if (!first || first.title?.kind !== TitleKind.SERIES)
    return first?.title?.adult ? kindLabel(first.title) : undefined;
  const numbers = units
    .flatMap((u) => (u.episode === undefined ? [] : [u.episode]))
    .sort((a, b) => a - b);
  if (numbers.length !== units.length || units.some((u) => u.season !== first.season))
    return `${units.length} ${units.length === 1 ? "episode" : "episodes"}`;
  const season =
    first.season === 0
      ? "Specials"
      : first.season !== undefined
        ? `Season ${first.season}`
        : undefined;
  const continuous = numbers.every((n, i) => n === (numbers[0] ?? 0) + i);
  const range =
    numbers.length === 1
      ? `Episode ${numbers[0]}`
      : continuous
        ? `Episodes ${numbers[0]}–${numbers.at(-1)}`
        : `${numbers.length} episodes`;
  return [season, range].filter(Boolean).join(" · ");
}

export function canRetrySearch(unit: ActivityUnit, now = Date.now()) {
  return (
    !unit.submitted &&
    !unit.inJellyfin &&
    unit.completedAt === undefined &&
    unit.nextAttempt !== undefined &&
    Number(unit.nextAttempt) * 1000 > now &&
    (!unit.releaseDate || unit.releaseDate <= new Date(now).toISOString().slice(0, 10))
  );
}

export function retryableSearches(rows: Row[], now = Date.now()) {
  const waiting = new Map<string, ActivityUnit>();
  for (const row of rows) {
    const unit = row.units[0];
    if (unit && canRetrySearch(unit, now)) waiting.set(unit.acquisitionId, unit);
  }
  return waiting;
}

export function activityRows(units: ActivityUnit[], downloads: Download[], offline: boolean) {
  const index = new Map(units.map((u) => [u.mediaId, u]));
  const rows: Row[] = [];
  function append(
    key: string,
    group: ActivityUnit[],
    details: ReturnType<typeof transferStatus>,
    total?: string,
  ) {
    const first = group[0];
    if (!first) return;
    const title = first.title?.displayTitle || "Download";
    rows.push({
      key,
      units: group,
      item: { title, total, subtitle: episodes(group), titleId: first.title?.id, ...details },
    });
  }

  // Ownership can split an acquisition or combine several requests into one pack.
  const owned = new Set<string>();
  for (const job of downloads) {
    const group = job.mediaIds.flatMap((id) => index.get(id) ?? []);
    if (!group.length) continue;
    for (const u of group) owned.add(u.mediaId);
    const state = transferStatus(job.progress, offline);
    if (state.state === "stalled" && state.recovering) {
      // The scheduled acquisition tracks replacement searches independently of peer retries.
      state.alternativeAt = group[0]?.nextAttempt;
    }
    if (finished(job.progress) && group.every((u) => u.inJellyfin)) continue;
    append(
      job.id,
      group,
      group.some((u) => u.jellyfinDelayed) ? indexingStatus(true) : state,
      job.progress?.sizeBytes ? bytes(job.progress.sizeBytes) : undefined,
    );
  }

  const today = new Date().toISOString().slice(0, 10);
  const pending = new Map<string, ActivityUnit[]>();
  for (const u of units) {
    if (owned.has(u.mediaId) || u.inJellyfin) continue;
    const date = u.releaseDate && u.releaseDate > today ? u.releaseDate : "";
    const key = [
      u.acquisitionId,
      u.title?.id,
      u.season,
      date,
      u.submitted,
      u.completedAt !== undefined,
      u.jellyfinDelayed,
    ].join(":");
    const group = pending.get(key) ?? [];
    group.push(u);
    pending.set(key, group);
  }
  for (const [key, group] of pending) if (group[0]) append(key, group, waitingStatus(group[0]));
  return rows.sort((a, b) => priority[a.item.state] - priority[b.item.state]);
}

export function groupHistory(units: ActivityUnit[], histories: ReplacementHistory[], rows: Row[]) {
  const groups = new Map(
    histories.map((history) => [history.acquisitionId, { history, units: [] as ActivityUnit[] }]),
  );
  for (const unit of units) groups.get(unit.acquisitionId)?.units.push(unit);

  // A pack can own several requests. Show each request's history only once.
  const active = new Map<string, { history: ReplacementHistory; units: ActivityUnit[] }[]>();
  for (const row of rows) {
    for (const unit of row.units) {
      const group = groups.get(unit.acquisitionId);
      if (!group) continue;
      const list = active.get(row.key) ?? [];
      list.push(group);
      active.set(row.key, list);
      groups.delete(unit.acquisitionId);
    }
  }

  return {
    active,
    completed: [...groups.values()].filter(
      (group) => group.units.length > 0 && group.units.every((unit) => unit.inJellyfin),
    ),
  };
}
