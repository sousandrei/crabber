import type { SelectedMedia } from "../../../api/generated/crabber/v1/selection_pb";
import type { Picks } from "./picks";

export function coverage(ids: string[], saved: ReadonlySet<string>, draft?: "all" | Set<string>) {
  const count = ids.filter((id) => saved.has(id) || draft === "all" || draft?.has(id)).length;
  const checked = draft === "all" || (ids.length > 0 && count === ids.length);
  return { checked, indeterminate: !checked && count > 0, count };
}

// Review one entry for each actual transfer, even when it crosses season boundaries.
export function removalJobs(rows: SelectedMedia[], ids: string[]) {
  const selected = new Set(ids);
  const jobs = new Map<string, SelectedMedia>();
  for (const row of rows) {
    if (!selected.has(row.mediaId)) continue;
    const key = row.downloadId ? `download/${row.downloadId}` : `search/${row.acquisitionId}`;
    jobs.set(key, row);
  }
  return [...jobs.values()];
}

// A draft for an entire group would re-request a just-deleted file.
// Keep only its outstanding additions when a removal overlaps it.
export function preserveAdditions(
  expanded: Picks,
  groups: Map<string, string[]>,
  saved: ReadonlySet<string>,
  removed: Set<string>,
) {
  const next = new Map(expanded);
  for (const [parent, ids] of groups) {
    if (next.get(parent) !== "all" || !ids.some((id) => removed.has(id))) continue;
    const additions = ids.filter((id) => !saved.has(id));
    if (additions.length) next.set(parent, new Set(additions));
    else next.delete(parent);
  }
  return next;
}

// Restoring any member restores its entire transfer. Keep the original scope
// until confirmation so a refreshed selection cannot silently expand it.
export function stageRemoval(
  staged: SelectedMedia[],
  rows: SelectedMedia[],
  ids: string[],
  checked: boolean,
) {
  const touched = new Set(ids);
  if (checked) return staged.filter((job) => !job.affectedMediaIds.some((id) => touched.has(id)));
  const pending = new Set(staged.flatMap((job) => job.affectedMediaIds));
  return [...staged, ...removalJobs(rows, ids).filter((job) => !pending.has(job.mediaId))];
}

// Preserve collection requests (including future episodes) on the wire,
// but count only the new episodes in the review.
export function missingEpisodes(
  expanded: Picks,
  groups: Map<string, string[]>,
  saved: ReadonlySet<string>,
) {
  const missing = new Set<string>();
  let overlaps = false;
  for (const [parent, pick] of expanded) {
    const ids = pick === "all" ? groups.get(parent) : pick;
    if (!ids || (Array.isArray(ids) && !ids.length)) return;
    for (const id of ids) {
      if (saved.has(id)) overlaps = true;
      else missing.add(id);
    }
  }
  return overlaps && missing.size ? [...missing] : undefined;
}
