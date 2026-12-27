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

export type RemovalJob = SelectedMedia & { retained?: string[] };

// Keep the original manifest for confirmation. Reselecting a member of a
// staged pack changes the desired subset, without expanding it to the pack.
export function stageRemoval(
  staged: RemovalJob[],
  rows: SelectedMedia[],
  ids: string[],
  checked: boolean,
): RemovalJob[] {
  const touched = new Set(ids);
  const pending = new Set(staged.flatMap((job) => job.affectedMediaIds));
  const next: RemovalJob[] = [];
  for (const job of staged) {
    const keeping = new Set(job.retained);
    for (const id of job.affectedMediaIds) {
      if (!touched.has(id)) continue;
      if (checked) keeping.add(id);
      else keeping.delete(id);
    }
    if (keeping.size < job.affectedMediaIds.length) next.push({ ...job, retained: [...keeping] });
  }
  if (!checked) next.push(...removalJobs(rows, ids).filter((job) => !pending.has(job.mediaId)));
  return next;
}

export function dropped(job: RemovalJob) {
  const keep = new Set(job.retained);
  return job.affectedMediaIds.filter((id) => !keep.has(id));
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
