import { useQuery } from "@tanstack/react-query";
import { Download as DownloadIcon } from "lucide-react";
import { useContext } from "react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Operations } from "../capacity/Capacity";
import { CatalogArtwork } from "../media/CatalogArtwork";
import { DownloadItem } from "./DownloadItem";
import { activityRows, type Row } from "./rows";
import { DownloadContext } from "./useDownloads";

function Transfer({ row }: { row: Row }) {
  const title = row.units[0]?.title;
  return <DownloadItem {...row.item} artwork={title && <CatalogArtwork title={title} />} />;
}

export function Activity() {
  return (
    <>
      <Operations />
      <Queue />
    </>
  );
}

function Queue() {
  const { api, downloadsConfigured } = useSession();
  const { snapshot, failed, retry } = useContext(DownloadContext);
  // Progress comes from the stream. Refresh metadata only when ownership or
  // completion changes, plus a slow check for scheduled work while visible.
  const jobs = snapshot?.downloads.map((d) => [d.id, d.mediaIds, d.progress?.fraction === 1]);
  const activity = useQuery({
    queryKey: ["selections", "activity", jobs],
    enabled: downloadsConfigured && !!snapshot,
    queryFn: ({ signal }) => api.selections.listActivity({}, { signal }),
    placeholderData: (previous) => previous,
    refetchInterval: 60000,
  });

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
  if (!snapshot || activity.isPending) return <Loading />;
  if (!activity.data)
    return (
      <RequestError
        title="Can’t load activity"
        pending={activity.isFetching}
        retry={activity.refetch}
      />
    );

  const rows = activityRows(activity.data.units, snapshot.downloads, snapshot.unavailable);
  return (
    <>
      {snapshot.clientDiskFull && (
        <p role="alert">The download folder is full. Free up space to continue.</p>
      )}
      {snapshot.unavailable && <p role="status">A download client is unavailable.</p>}
      {!rows.length && !snapshot.unavailable && !snapshot.clientDiskFull && (
        <ContentState
          icon={DownloadIcon}
          title="No active downloads"
          description="Requests and downloads will appear here as soon as they start."
        />
      )}
      <div>
        {rows.map((row) => (
          <Transfer key={row.key} row={row} />
        ))}
      </div>
    </>
  );
}
