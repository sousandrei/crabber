import { useContext } from "react";
import { finished } from "../activity/status";
import { DownloadContext } from "../activity/useDownloads";
import type { RemovalJob } from "../media/seasons/selection";
import styles from "./Capacity.module.css";
import { useResources } from "./queries";
import { bytes, type Sizes } from "./sizes";

export function Recovery({
  items,
  mixed,
  files,
}: {
  items: RemovalJob[];
  mixed: boolean;
  files: Sizes;
}) {
  const { snapshot } = useContext(DownloadContext);
  const { data } = useResources();
  const jobs = new Map(snapshot?.downloads.map((job) => [job.id, job]));
  const sums = new Map<string, bigint>();
  let unknown = false;
  for (const item of items) {
    if (!item.downloadId) continue;
    const verified = item.affectedMediaIds.map((id) => files.get(id));
    const client = verified[0]?.client;
    if (
      client &&
      verified.every((file) => file?.downloadId === item.downloadId && file?.client === client)
    ) {
      const size = verified.reduce((total, file) => total + (file?.bytes ?? 0n), 0n);
      sums.set(client, (sums.get(client) ?? 0n) + size);
      continue;
    }
    const job = jobs.get(item.downloadId);
    if (
      !job?.progress?.sizeBytes ||
      !finished(job.progress) ||
      job.mediaIds.length !== item.affectedMediaIds.length ||
      !job.mediaIds.every((id) => item.affectedMediaIds.includes(id))
    ) {
      unknown = true;
      continue;
    }
    const key = data?.volumes.length === 1 ? data.volumes[0]?.client : "";
    sums.set(key ?? "", (sums.get(key ?? "") ?? 0n) + job.progress.sizeBytes);
  }
  const released = [...sums.values()].reduce((a, b) => a + b, 0n);
  return (
    <div className={styles.recovery}>
      <strong>
        {released ? `About ${bytes(released)} could be freed` : "Space to recover is unknown"}
      </strong>
      {data?.volumes.map((v) => {
        const removing = sums.get(v.client);
        const free = v.availableBytes;
        if (free === undefined) return null;
        const after = removing !== undefined ? free + removing : undefined;
        return (
          <span key={v.client}>
            {data.volumes.length > 1 ? `${v.client} · ` : ""}
            {bytes(free)} free now
            {after !== undefined &&
              !unknown &&
              (!v.totalBytes || after <= v.totalBytes) &&
              ` → ~${bytes(after)} after removal`}
          </span>
        );
      })}
      {unknown && released > 0n && <span>Only includes downloads with known sizes.</span>}
      {mixed && <span>New downloads aren’t included.</span>}
    </div>
  );
}
