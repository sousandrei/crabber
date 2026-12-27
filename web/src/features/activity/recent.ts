import type { Download } from "../../api/generated/crabber/v1/download_pb";
import type { ActivityUnit } from "../../api/generated/crabber/v1/selection_pb";
import type { groupHistory, Row } from "./rows";

export const recentHours = 6;
export const windowMs = recentHours * 60 * 60 * 1000;

type History = ReturnType<typeof groupHistory>["completed"];

export function recentDownloads(
  units: ActivityUnit[],
  downloads: Download[],
  active: Row[],
  histories: History,
  now: number,
) {
  const busy = new Set(active.flatMap((row) => row.units.map((unit) => unit.mediaId)));
  const jobs = new Map(downloads.map((job) => [job.id, job]));
  const groups = new Map<string, ActivityUnit[]>();
  for (const unit of units) {
    if (!unit.completedDownloadId) continue;
    const group = groups.get(unit.completedDownloadId) ?? [];
    group.push(unit);
    groups.set(unit.completedDownloadId, group);
  }

  const entries = Array.from(groups)
    .flatMap(([id, group]) => {
      const first = group[0];
      if (!first?.title || group.some((u) => !u.inJellyfin || busy.has(u.mediaId))) return [];
      const completed = Math.max(...group.map((u) => Number(u.completedAt ?? 0n))) * 1000;
      const expires = completed + windowMs;
      if (!completed || expires <= now) return [];
      return [
        {
          key: `${first.mediaId}-${completed}`,
          title: first.title,
          units: group,
          client: first.completedClient,
          job: jobs.get(id),
          completed,
          expires,
          attempts: [] as History,
        },
      ];
    })
    .sort((a, b) => b.completed - a.completed);

  // A single acquisition can split into multiple downloads. Explain it once.
  const assigned = new Set<string>();
  const byRequest = new Map(histories.map((h) => [h.history.acquisitionId, h]));
  for (const entry of entries) {
    for (const { acquisitionId } of entry.units) {
      const group = byRequest.get(acquisitionId);
      if (group && !assigned.has(acquisitionId)) {
        entry.attempts.push(group);
        assigned.add(acquisitionId);
      }
    }
  }
  return entries;
}

export type RecentDownload = ReturnType<typeof recentDownloads>[number];
