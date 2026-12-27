import { useQuery } from "@tanstack/react-query";
import { Download as DownloadIcon } from "lucide-react";
import { useContext } from "react";
import { useSession } from "../../api/context";
import type { Download } from "../../api/generated/crabber/v1/download_pb";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { useImage } from "../media/CatalogArtwork";
import { DownloadItem } from "./DownloadItem";
import { DownloadContext } from "./useDownloads";

function Transfer({ item, offline }: { item: Download; offline: boolean }) {
  const { api } = useSession();
  const id = item.mediaIds[0];
  const { data } = useQuery({
    queryKey: ["title", id],
    enabled: Boolean(id),
    queryFn: ({ signal }) => api.discovery.getTitle({ id }, { signal }),
  });
  const { url } = useImage(data?.title);
  const label = data?.title?.displayTitle ?? "Download";
  const title = item.mediaIds.length > 1 ? `${label} + ${item.mediaIds.length - 1} more` : label;
  const p = item.progress;
  if (!p)
    return (
      <DownloadItem
        src={url}
        title={title}
        state={offline ? "unavailable" : "processing"}
        message="Waiting for a progress update"
      />
    );
  const percent = Math.floor(p.fraction * 100);
  if (p.needsReplacement || p.state.toLowerCase().includes("stalled"))
    return (
      <DownloadItem
        src={url}
        title={title}
        state="stalled"
        percent={percent}
        message={p.needsReplacement ? "Waiting for a replacement" : "Waiting for progress"}
      />
    );
  if (p.fraction >= 1)
    return <DownloadItem src={url} title={title} state="processing" message={p.state} />;
  const speed = p.bytesPerSecond
    ? new Intl.NumberFormat(undefined, {
        style: "unit",
        unit: "megabyte-per-second",
        maximumFractionDigits: 2,
      }).format(Number(p.bytesPerSecond) / 1e6)
    : undefined;
  const eta =
    p.etaSeconds && p.etaSeconds < 8640000n
      ? `${Math.ceil(Number(p.etaSeconds) / 60).toLocaleString()} min left`
      : undefined;
  return (
    <DownloadItem
      src={url}
      title={title}
      state="downloading"
      percent={percent}
      speed={speed}
      eta={eta}
    />
  );
}

export function Activity() {
  const { downloadsConfigured } = useSession();
  const { snapshot, failed, retry } = useContext(DownloadContext);
  if (!downloadsConfigured)
    return (
      <ContentState
        icon={DownloadIcon}
        title="No download client configured"
        description="Connect qBittorrent or SABnzbd to see download progress here."
      />
    );
  if (failed)
    return <RequestError title="Can’t reach download clients" pending={false} retry={retry} />;
  if (!snapshot) return <Loading />;
  return (
    <>
      {snapshot.clientDiskFull && <p role="alert">The download folder is full.</p>}
      {snapshot.unavailable && <p role="status">A download client is unavailable.</p>}
      {!snapshot.downloads.length && !snapshot.unavailable && (
        <ContentState
          icon={DownloadIcon}
          title="No active downloads"
          description="New downloads will appear here as soon as they start."
        />
      )}
      {snapshot.downloads.map((item) => (
        <Transfer key={item.id} item={item} offline={snapshot.unavailable} />
      ))}
    </>
  );
}
