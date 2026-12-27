import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Download as DownloadIcon } from "lucide-react";
import { useContext } from "react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Operations } from "../capacity/Capacity";
import { CatalogArtwork } from "../media/CatalogArtwork";
import { DownloadItem } from "./DownloadItem";
import { RecentActivity } from "./RecentActivity";
import { ReleaseHistory } from "./ReleaseHistory";
import { recentDownloads } from "./recent";
import { activityRows, groupHistory } from "./rows";
import { useActivity } from "./useActivity";
import { DownloadContext } from "./useDownloads";
import { useRecent } from "./useRecent";

export function Activity() {
  return (
    <>
      <Operations />
      <Queue />
    </>
  );
}

function RetryIndexing({ ids }: { ids: string[] }) {
  const { api } = useSession();
  const client = useQueryClient();
  const retry = useMutation({
    mutationFn: async () => {
      for (const mediaId of ids) await api.selections.retryLibraryUpdate({ mediaId });
    },
    onSettled: () => client.invalidateQueries({ queryKey: ["selections", "activity"] }),
  });

  return (
    <div>
      <Button variant="secondary" pending={retry.isPending} onClick={() => retry.mutate()}>
        Retry Jellyfin update
      </Button>
      {retry.isError && (
        <p role="alert">Couldn’t request an update. Check your Jellyfin connection.</p>
      )}
    </div>
  );
}

function Queue() {
  const { downloadsConfigured } = useSession();
  const { snapshot, failed, retry } = useContext(DownloadContext);
  const activity = useActivity();
  const { dismiss, dismissed, now } = useRecent(activity.data?.units ?? []);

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
  const { active, completed } = groupHistory(activity.data.units, activity.data.replacements, rows);
  const recent = recentDownloads(
    activity.data.units,
    snapshot.downloads,
    rows,
    completed,
    now,
  ).filter((entry) => !dismissed[entry.key]);
  return (
    <>
      {snapshot.clientDiskFull && (
        <p role="alert">The download folder is full. Free up space to continue.</p>
      )}
      {snapshot.unavailable && <p role="status">A download client is unavailable.</p>}
      {!rows.length && !recent.length && !snapshot.unavailable && !snapshot.clientDiskFull && (
        <ContentState
          icon={DownloadIcon}
          title="No active downloads"
          description="Requests and downloads will appear here as soon as they start."
        />
      )}
      <div>
        {rows.map((row) => {
          const title = row.units[0]?.title;
          const delayed = row.units
            .filter((unit) => unit.jellyfinDelayed)
            .map((unit) => unit.mediaId);
          return (
            <DownloadItem
              key={row.key}
              {...row.item}
              recovery={delayed.length > 0 && <RetryIndexing ids={delayed} />}
              artwork={title && <CatalogArtwork title={title} />}
              history={active
                .get(row.key)
                ?.map((group) => <ReleaseHistory key={group.history.acquisitionId} {...group} />)}
            />
          );
        })}
      </div>
      <RecentActivity entries={recent} dismiss={dismiss} />
    </>
  );
}
