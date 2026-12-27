import type { Download } from "../../api/generated/crabber/v1/download_pb";
import type { MediaFile } from "../../api/generated/crabber/v1/system_pb";

const scales = [
  [1e12, "TB"],
  [1e9, "GB"],
  [1e6, "MB"],
  [1e3, "kB"],
  [1, "B"],
] as const;
const decimal = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

export function bytes(amount: bigint) {
  const n = Number(amount);
  const [scale, unit] = scales.find(([scale]) => n >= scale) ?? [1, "B"];
  return `${decimal.format(n / scale)} ${unit}`;
}

export type Sizes = ReadonlyMap<string, MediaFile>;

// File stamps describe individual files. Client totals describe whole jobs,
// so never add the same pack twice or attribute it to a subset of its files.
export function footprint(ids: string[], files: Sizes, transfers: ReadonlyMap<string, Download>) {
  const selected = new Set(ids);
  const counted = new Set<string>();
  let size = 0n;
  let estimated = false;
  for (const id of selected) {
    if (counted.has(id)) continue;
    const job = transfers.get(id);
    const full = job?.progress?.sizeBytes;
    const file = files.get(id);
    if (file && (!job || file.downloadId === job.id)) {
      size += file.bytes;
      counted.add(id);
    } else if (full && job?.mediaIds.every((key) => selected.has(key) && !files.has(key))) {
      estimated = true;
      size += full;
      for (const key of job.mediaIds) counted.add(key);
    }
  }
  if (!counted.size) return;
  return { size, estimated, partial: counted.size !== selected.size };
}

export function sizeLabel(value: ReturnType<typeof footprint>) {
  if (!value) return;
  return `${value.estimated ? "~" : ""}${bytes(value.size)}${value.partial ? " +" : ""}`;
}
