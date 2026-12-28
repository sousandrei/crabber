import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Check, Download as DownloadIcon, RefreshCw } from "lucide-react";
import { useContext, useEffect } from "react";
import { useSession } from "../../api/context";
import type { ActivityUnit } from "../../api/generated/crabber/v1/selection_pb";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { IconButton } from "../../components/IconButton/IconButton";
import { Loading, RequestError } from "../../components/RequestState";
import { Operations } from "../capacity/Capacity";
import { CatalogArtwork } from "../media/CatalogArtwork";
import { Cleanup } from "./Cleanup";
import { DownloadItem } from "./DownloadItem";
import { RecentActivity } from "./RecentActivity";
import { ReleaseHistory } from "./ReleaseHistory";
import { ReleasePicker } from "./ReleasePicker";
import { recentDownloads } from "./recent";
import { activityRows, groupHistory, retryableSearches } from "./rows";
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

function RetryStalled({ id, title }: { id: string; title: string }) {
  const { api } = useSession();
  const { mutate, reset, isPending, isSuccess, isError } = useMutation({
    mutationFn: () => api.downloads.retryStalled({ downloadId: id }),
  });
  useEffect(() => {
    if (!isSuccess) return;
    const timer = setTimeout(reset, 5000);
    return () => clearTimeout(timer);
  }, [isSuccess, reset]);
  return (
    <>
      {isError && <span role="alert">Couldn’t retry</span>}
      <IconButton
        icon={isSuccess ? Check : RefreshCw}
        label={`${isSuccess ? "Recovery requested" : "Find peers now"} · ${title}`}
        variant="ghost"
        disabled={isPending || isSuccess}
        onClick={() => mutate()}
      />
    </>
  );
}

function useRetrySearch() {
  const { api } = useSession();
  const client = useQueryClient();
  return useMutation({
    mutationFn: async (units: ActivityUnit[]) => {
      let failed = false;
      for (const { mediaId, acquisitionId } of units) {
        try {
          await api.selections.retrySearch({ mediaId, acquisitionId });
        } catch {
          failed = true;
        }
      }
      if (failed) throw new Error("Some searches could not be restarted");
    },
    onSettled: () => client.invalidateQueries({ queryKey: ["selections", "activity"] }),
  });
}

function Queue() {
  const search = useRetrySearch();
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
  const waiting = retryableSearches(rows);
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
      {(snapshot.clientDiskFull ||
        activity.data.units.some((unit) => unit.requiredBytes !== undefined)) && (
        <Cleanup units={activity.data.units} full={snapshot.clientDiskFull} />
      )}
      {snapshot.unavailable && <p role="status">A download client is unavailable.</p>}
      {!rows.length && !recent.length && !snapshot.unavailable && !snapshot.clientDiskFull && (
        <ContentState
          icon={DownloadIcon}
          title="No active downloads"
          description="Requests and downloads will appear here as soon as they start."
        />
      )}
      {waiting.size > 1 && (
        <div style={{ textAlign: "end" }}>
          <Button
            variant="ghost"
            pending={search.isPending && search.variables.length > 1}
            disabled={search.isPending}
            onClick={() => search.mutate([...waiting.values()])}
          >
            <RefreshCw size={16} aria-hidden /> Retry all
          </Button>
        </div>
      )}
      {search.isError && (
        <p role="alert">Couldn’t restart every search. Check the waiting requests and try again.</p>
      )}
      <div>
        {rows.map((row) => {
          const title = row.units[0]?.title;
          const pending = row.units[0];
          const stalled =
            row.item.state === "stalled" &&
            (row.item.alternativeAt !== undefined || row.item.recovering);
          const retryable = pending && waiting.get(pending.acquisitionId) === pending;
          const replaceable =
            row.item.state === "stalled" &&
            !snapshot.clientDiskFull &&
            !snapshot.unavailable &&
            row.units.every((unit) => unit.acquisitionId === pending?.acquisitionId);
          const delayed = row.units
            .filter((unit) => unit.jellyfinDelayed)
            .map((unit) => unit.mediaId);
          return (
            <DownloadItem
              key={row.key}
              {...row.item}
              action={
                ((stalled && !snapshot.clientDiskFull) || retryable || replaceable) && (
                  <>
                    {stalled && !snapshot.clientDiskFull ? (
                      <RetryStalled id={row.key} title={row.item.title} />
                    ) : (
                      pending &&
                      retryable && (
                        <IconButton
                          label={`Retry now · ${row.item.title}`}
                          icon={RefreshCw}
                          variant="ghost"
                          disabled={search.isPending}
                          onClick={() => search.mutate([pending])}
                        />
                      )
                    )}
                    {pending && (replaceable || retryable) && (
                      <ReleasePicker
                        key={pending.acquisitionId}
                        acquisitionId={pending.acquisitionId}
                        downloadId={replaceable ? row.key : ""}
                        title={[row.item.title, row.item.subtitle].filter(Boolean).join(" · ")}
                        percent={row.item.state === "stalled" ? row.item.percent : undefined}
                      />
                    )}
                  </>
                )
              }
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
