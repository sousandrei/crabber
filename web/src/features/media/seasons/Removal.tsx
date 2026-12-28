import { ScrollArea } from "@base-ui/react/scroll-area";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useSession } from "../../../api/context";
import type {
  ListEpisodesResponse,
  ListSeasonsResponse,
} from "../../../api/generated/crabber/v1/discovery_pb";
import type { SelectedMedia } from "../../../api/generated/crabber/v1/selection_pb";
import { AlertDialog } from "../../../components/Overlay/AlertDialog";
import { useFileSizes } from "../../capacity/queries";
import { Recovery } from "../../capacity/Recovery";
import { bytes } from "../../capacity/sizes";
import { useTitleRequests } from "../options/Requests";
import styles from "./SeasonList.module.css";
import type { RemovalJob } from "./selection";

type Props = {
  id: string;
  name: string;
  items: RemovalJob[];
  additions?: string[];
  cancelling?: boolean;
  onConfirm?: () => void;
  onDismiss?: () => void;
};

function useLabels(id: string, name: string, ids: string[]) {
  const cache = useQueryClient();
  const { api, adult } = useSession();

  return useQuery({
    queryKey: ["removal-labels", id, ids, adult],
    retry: false,
    queryFn: async ({ signal }) => {
      const missing = new Set(ids);
      if (missing.has(id) && missing.size === 1) return [{ id, label: name }];

      const seasons =
        cache.getQueryData<ListSeasonsResponse>(["seasons", id, adult])?.seasons ?? [];
      const parents = seasons.flatMap(({ title, position }) =>
        title?.id ? [{ key: title.id, season: position }] : [],
      );
      if (!parents.length) parents.push({ key: id, season: undefined });

      const labels: { id: string; label: string; season: number; episode: number }[] = [];
      // Read open seasons first. Only a pack spanning unloaded episodes needs more data.
      const sources = parents.map(({ key, season }) => {
        const queryKey = ["episodes", key, adult];
        return { season, queryKey, key, known: cache.getQueryData<ListEpisodesResponse>(queryKey) };
      });
      sources.sort((a, b) => Number(!!b.known) - Number(!!a.known));

      for (const { key, season, queryKey, known } of sources) {
        if (!missing.size) break;
        const data =
          known ?? (await api.discovery.listEpisodes({ adult, parentId: key }, { signal }));
        if (!known) cache.setQueryData(queryKey, data);

        for (const { title, position } of data.episodes) {
          if (!title?.id || !missing.delete(title.id)) continue;
          const prefix = [
            season != null ? `S${season}` : "",
            position != null ? `E${position}` : "",
          ].join("");
          labels.push({
            id: title.id,
            season: season ?? 0,
            episode: position ?? 0,
            label: [prefix, title.displayTitle].filter(Boolean).join(" · "),
          });
        }
      }

      if (missing.size) throw new Error("Missing episode details");
      return labels.sort((a, b) => a.season - b.season || a.episode - b.episode);
    },
  });
}

function unchanged(item: SelectedMedia, current?: SelectedMedia) {
  const { downloadId, acquisitionId, affectedMediaIds: ids } = item;
  const scope = new Set(ids);
  return (
    scope.has(item.mediaId) &&
    scope.size === ids.length &&
    current?.downloadId === downloadId &&
    current?.acquisitionId === acquisitionId &&
    current.affectedMediaIds.length === ids.length &&
    new Set(current.affectedMediaIds).size === ids.length &&
    current.affectedMediaIds.every((key) => scope.has(key))
  );
}

export function Removal({
  id,
  name,
  items,
  cancelling = false,
  additions = [],
  onConfirm,
  onDismiss,
}: Props) {
  const { adult } = useSession();
  const { review, change, ready, selection } = useTitleRequests();
  const ids = items.flatMap((item) => item.affectedMediaIds);
  const files = useFileSizes(ids);
  const sizes = new Map([...files].map(([key, file]) => [key, bytes(file.bytes)]));
  const labels = useLabels(id, name, ids);
  const cache = useQueryClient();
  const seasons = cache.getQueryData<ListSeasonsResponse>(["seasons", id, adult])?.seasons ?? [];
  const names = new Map(seasons.map(({ title }) => [title?.id, title?.displayTitle]));
  const extra = useLabels(
    id,
    name,
    additions.filter((key) => !names.has(key)),
  );
  const retained = new Set(items.flatMap((item) => item.retained ?? []));
  const mixed = additions.length > 0 || retained.size > 0;
  const current = new Map(selection?.selected.map((row) => [row.mediaId, row]));
  const valid =
    ids.length > 0 &&
    new Set(ids).size === ids.length &&
    items.every((item) => unchanged(item, current.get(item.mediaId)));
  const hasDownload = items.some((item) => item.downloadId);
  const multiple = items.length > 1;
  const pack = ids.length > 1;
  const description = cancelling
    ? "This stops the download and removes its files for everyone."
    : retained.size
      ? hasDownload
        ? "The whole pack will be deleted for everyone. Selected episodes will be requested again and may be unavailable until they download."
        : "Crabber will replace the pending request with just the episodes you selected."
      : multiple
        ? `This affects ${ids.length} episodes across ${items.length} requests. Downloaded files will be deleted for everyone and pending requests cancelled.`
        : !hasDownload
          ? "Crabber will stop looking for the items below for everyone."
          : pack
            ? `These ${ids.length} episodes share one download. Deleting it removes all of them from the shared library.`
            : "This deletes the file from the shared library for everyone.";

  return (
    <AlertDialog
      title={
        mixed
          ? "Change which episodes you keep?"
          : multiple
            ? "Remove selected episodes?"
            : !hasDownload
              ? "Cancel request?"
              : pack
                ? "Delete entire pack?"
                : cancelling
                  ? "Cancel download?"
                  : "Delete download?"
      }
      description={description}
      confirmLabel={
        mixed
          ? hasDownload
            ? "Delete and download"
            : "Update requests"
          : multiple
            ? "Remove episodes"
            : !hasDownload
              ? "Cancel request"
              : pack
                ? "Delete pack"
                : cancelling
                  ? "Cancel download"
                  : "Delete download"
      }
      confirmDisabled={!ready || !valid || !labels.isSuccess || !extra.isSuccess}
      onDismiss={onDismiss ?? (() => review(undefined))}
      onConfirm={() => {
        if (!valid || !ready || !labels.isSuccess || !extra.isSuccess) return;
        if (onConfirm) onConfirm();
        else change({ kind: "batch", ids: [], items });
      }}
    >
      {!valid || labels.isError || extra.isError ? (
        <span role="alert">Couldn’t verify all affected titles. Close and try again.</span>
      ) : labels.isPending || extra.isPending ? (
        <span role="status">Checking affected episodes…</span>
      ) : (
        <>
          {hasDownload && <Recovery items={items} files={files} mixed={mixed} />}
          <ScrollArea.Root className={styles.scope}>
            <ScrollArea.Viewport
              className={styles.list}
              style={{ overflow: "hidden auto" }}
              aria-label="Affected titles"
            >
              <ScrollArea.Content className={styles.content} style={{ minWidth: 0 }}>
                <div className={styles.review}>
                  {additions.length > 0 && (
                    <>
                      <strong>Download</strong>
                      <ul className={styles.affected}>
                        {additions
                          .filter((key) => names.has(key))
                          .map((key) => (
                            <li key={key}>{names.get(key)}</li>
                          ))}
                        {extra.data.map(({ id, label }) => (
                          <li key={id}>
                            <span>{label}</span>
                            {sizes.get(id) && <small>{sizes.get(id)}</small>}
                          </li>
                        ))}
                      </ul>
                    </>
                  )}
                  {retained.size > 0 && (
                    <>
                      <strong>Request again</strong>
                      <ul className={styles.affected}>
                        {labels.data
                          .filter((row) => retained.has(row.id))
                          .map(({ id, label }) => (
                            <li key={id}>
                              <span>{label}</span>
                              {sizes.get(id) && <small>{sizes.get(id)}</small>}
                            </li>
                          ))}
                      </ul>
                    </>
                  )}
                  {mixed && <strong>{hasDownload ? "Remove" : "Cancel request"}</strong>}
                  <ul className={styles.affected}>
                    {labels.data
                      .filter((row) => !retained.has(row.id))
                      .map(({ id, label }) => (
                        <li key={id}>
                          <span>{label}</span>
                          {sizes.get(id) && <small>{sizes.get(id)}</small>}
                        </li>
                      ))}
                  </ul>
                </div>
              </ScrollArea.Content>
            </ScrollArea.Viewport>
            <ScrollArea.Scrollbar className={styles.bar}>
              <ScrollArea.Thumb className={styles.thumb} />
            </ScrollArea.Scrollbar>
          </ScrollArea.Root>
        </>
      )}
    </AlertDialog>
  );
}
