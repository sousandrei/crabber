import { HardDrive } from "lucide-react";
import { useContext } from "react";
import type { MediaVolume } from "../../api/generated/crabber/v1/system_pb";
import { DownloadContext } from "../activity/useDownloads";
import styles from "./Capacity.module.css";
import { useFileSizes, useResources } from "./queries";
import { bytes, footprint, sizeLabel } from "./sizes";

function usage(total: bigint, free: bigint) {
  return Math.max(0, Math.min(100, 100 - (Number(free) * 100) / Number(total)));
}

function Disk({ volume, multiple }: { volume: MediaVolume; multiple: boolean }) {
  const { totalBytes: total, availableBytes: free } = volume;
  const label = multiple ? volume.client : `Media storage · ${volume.client}`;
  return (
    <div className={styles.disk}>
      <span>
        <HardDrive size={17} aria-hidden />
        {label}
      </span>
      {total && free !== undefined ? (
        <>
          <strong>{bytes(free)} free</strong>
          <meter aria-label={`${label} used`} max={100} value={usage(total, free)} />
          <small>
            {bytes(total - free)} used of {bytes(total)}
          </small>
        </>
      ) : (
        <strong>Unavailable</strong>
      )}
    </div>
  );
}

export function Operations() {
  const { data, isPending } = useResources(5000);
  if (!data) return <p role="status">{isPending ? "Checking storage…" : "Storage unavailable"}</p>;
  const { volumes, reservedBytes } = data;
  return (
    <section aria-label="Media storage" className={styles.overview}>
      <div className={styles.stats}>
        {volumes.length ? (
          volumes.map((v) => <Disk key={v.client} volume={v} multiple={volumes.length > 1} />)
        ) : (
          <div>
            <span>
              <HardDrive size={17} aria-hidden />
              Media storage
            </span>
            <strong>{data.storageReady ? "Not configured" : "Unavailable"}</strong>
          </div>
        )}
      </div>
      {reservedBytes !== undefined && reservedBytes > 0n && (
        <p className={styles.reserved}>{bytes(reservedBytes)} reserved for downloads</p>
      )}
    </section>
  );
}

function freeSpaceLabel(volumes: MediaVolume[]) {
  // Clients can share a disk. Show what fits whichever client handles the request.
  let free: bigint | undefined;
  for (const { availableBytes } of volumes) {
    if (availableBytes === undefined) return "Storage offline";
    if (free === undefined || availableBytes < free) free = availableBytes;
  }
  return free === undefined ? undefined : `${bytes(free)} free`;
}

export function FreeSpace({ ids = [] }: { ids?: string[] }) {
  const { data } = useResources();
  const files = useFileSizes(ids);
  const { snapshot } = useContext(DownloadContext);
  const jobs = new Map(
    snapshot?.downloads.flatMap((job) => job.mediaIds.map((id) => [id, job] as const)),
  );
  const size = sizeLabel(footprint(ids, files, jobs));
  const free = data && (data.storageReady ? freeSpaceLabel(data.volumes) : "Storage offline");

  const parts = [];
  if (size) parts.push(`${size} selected`);
  if (free) parts.push(free);
  if (data?.reservedBytes) parts.push(`${bytes(data.reservedBytes)} reserved`);
  if (!parts.length) return null;
  return (
    <span className={styles.hint}>
      <HardDrive size={15} aria-hidden />
      {parts.join(" · ")}
    </span>
  );
}
