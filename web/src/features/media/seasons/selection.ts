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
