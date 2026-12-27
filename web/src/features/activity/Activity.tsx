import { Download as DownloadIcon } from "lucide-react";
import { useContext } from "react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { Operations } from "../capacity/Capacity";
import { CatalogArtwork } from "../media/CatalogArtwork";
import { DownloadItem } from "./DownloadItem";
import { ReleaseHistory } from "./ReleaseHistory";
import styles from "./ReleaseHistory.module.css";
import { activityRows, groupHistory } from "./rows";
import { useActivity } from "./useActivity";
import { DownloadContext } from "./useDownloads";

export function Activity() {
  return (
    <>
      <Operations />
      <Queue />
    </>
  );
}

function Queue() {
  const { downloadsConfigured } = useSession();
  const { snapshot, failed, retry } = useContext(DownloadContext);
  const activity = useActivity();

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
  return (
    <>
      {snapshot.clientDiskFull && (
        <p role="alert">The download folder is full. Free up space to continue.</p>
      )}
      {snapshot.unavailable && <p role="status">A download client is unavailable.</p>}
      {!rows.length && !completed.length && !snapshot.unavailable && !snapshot.clientDiskFull && (
        <ContentState
          icon={DownloadIcon}
          title="No active downloads"
          description="Requests and downloads will appear here as soon as they start."
        />
      )}
      <div>
        {rows.map((row) => {
          const title = row.units[0]?.title;
          return (
            <DownloadItem
              key={row.key}
              {...row.item}
              artwork={title && <CatalogArtwork title={title} />}
              history={active
                .get(row.key)
                ?.map((group) => <ReleaseHistory key={group.history.acquisitionId} {...group} />)}
            />
          );
        })}
      </div>
      {completed.length > 0 && (
        <section className={styles.completed}>
          <h2>Ready in Jellyfin</h2>
          {completed.map((group) => (
            <ReleaseHistory key={group.history.acquisitionId} {...group} completed />
          ))}
        </section>
      )}
    </>
  );
}
