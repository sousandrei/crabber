import { Cpu, HardDrive, MemoryStick, Server } from "lucide-react";
import { useContext } from "react";
import { useSession } from "../../api/context";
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

function uptime(seconds: bigint) {
  const minutes = Math.floor(Number(seconds) / 60);
  if (minutes < 1) return "under a minute";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return hours < 24
    ? `${hours} hr ${minutes % 60} min`
    : `${Math.floor(hours / 24)} d ${hours % 24} hr`;
}

export function Operations() {
  const { downloadsConfigured } = useSession();
  const { data, isPending } = useResources(5000);
  const { failed, snapshot } = useContext(DownloadContext);
  if (!data)
    return <p role="status">{isPending ? "Checking server…" : "Server metrics unavailable"}</p>;
  const { volumes, cpuPercent, totalMemory, availableMemory, info, reservedBytes } = data;
  const rates = snapshot?.downloads.reduce(
    (sum, d) => sum + (d.progress?.bytesPerSecond ?? 0n),
    0n,
  );
  return (
    <section aria-label="Server resources" className={styles.overview}>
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
        <div>
          <span>
            <Cpu size={17} aria-hidden />
            Server CPU
          </span>
          <strong>{cpuPercent === undefined ? "Sampling…" : `${Math.round(cpuPercent)}%`}</strong>
        </div>
        <div>
          <span>
            <MemoryStick size={17} aria-hidden />
            Memory
          </span>
          <strong>
            {totalMemory && availableMemory !== undefined ? (
              <>
                {bytes(totalMemory - availableMemory)} <small>of {bytes(totalMemory)}</small>
              </>
            ) : (
              "Unavailable"
            )}
          </strong>
        </div>
      </div>
      <div className={styles.health}>
        <span>
          <Server size={15} aria-hidden />
          Crabber {info?.version}
          {info && ` · Up ${uptime(info.uptimeSeconds)}`}
        </span>
        <span data-ok={data.databaseReady}>
          Database {data.databaseReady ? "online" : "unavailable"}
        </span>
        {downloadsConfigured && (
          <span data-ok={!!snapshot && !failed && !snapshot?.unavailable}>
            {failed || snapshot?.unavailable
              ? "Client connection interrupted"
              : snapshot
                ? "Download feed live"
                : "Connecting…"}
          </span>
        )}
        {reservedBytes !== undefined && reservedBytes > 0n && (
          <span>{bytes(reservedBytes)} reserved</span>
        )}
        {rates !== undefined && rates > 0n && <span>{bytes(rates)}/s reported</span>}
      </div>
    </section>
  );
}

export function FreeSpace({ ids = [] }: { ids?: string[] }) {
  const { data } = useResources();
  const files = useFileSizes(ids);
  const { snapshot } = useContext(DownloadContext);
  const jobs = new Map(
    snapshot?.downloads.flatMap((job) => job.mediaIds.map((id) => [id, job] as const)),
  );
  const size = sizeLabel(footprint(ids, files, jobs));
  const parts =
    data?.volumes.map(
      (v) =>
        `${data.volumes.length > 1 ? `${v.client} ` : ""}${v.availableBytes === undefined ? "Storage offline" : `${bytes(v.availableBytes)} free`}`,
    ) ?? [];
  if (size) parts.unshift(`${size} selected`);
  if (data?.reservedBytes) parts.push(`${bytes(data.reservedBytes)} reserved`);
  if (!parts.length) return null;
  return (
    <span className={styles.hint}>
      <HardDrive size={15} aria-hidden />
      {parts.join(" · ")}
    </span>
  );
}
