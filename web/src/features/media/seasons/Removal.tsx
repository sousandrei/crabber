import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useSession } from "../../../api/context";
import type {
  ListEpisodesResponse,
  ListSeasonsResponse,
} from "../../../api/generated/crabber/v1/discovery_pb";
import type { SelectedMedia } from "../../../api/generated/crabber/v1/selection_pb";
import { AlertDialog } from "../../../components/Overlay/AlertDialog";
import { useTitleRequests } from "../options/Requests";
import styles from "./SeasonList.module.css";

type Props = { id: string; name: string; item: SelectedMedia };

function useLabels({ id, name, item }: Props) {
  const cache = useQueryClient();
  const { api } = useSession();
  const ids = item.affectedMediaIds;
  return useQuery({
    queryKey: ["removal-labels", id, ids],
    retry: false,
    queryFn: async ({ signal }) => {
      const missing = new Set(ids);
      if (id === item.mediaId && missing.has(id) && missing.size === 1)
        return [{ id, label: name }];

      const seasons = cache.getQueryData<ListSeasonsResponse>(["seasons", id])?.seasons ?? [];
      const parents = seasons.flatMap(({ title, position }) =>
        title?.id ? [{ key: title.id, season: position }] : [],
      );
      if (!parents.length) parents.push({ key: id, season: undefined });

      const labels: { id: string; label: string; season: number; episode: number }[] = [];
      // Read open seasons first. Only a pack spanning unloaded episodes needs more data.
      const sources = parents.map(({ key, season }) => {
        const queryKey = ["episodes", key];
        return { season, queryKey, key, known: cache.getQueryData<ListEpisodesResponse>(queryKey) };
      });
      sources.sort((a, b) => Number(!!b.known) - Number(!!a.known));

      for (const { key, season, queryKey, known } of sources) {
        if (!missing.size) break;
        const data = known ?? (await api.discovery.listEpisodes({ parentId: key }, { signal }));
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

export function Removal(props: Props) {
  const { item } = props;
  const { review, change, ready, selection } = useTitleRequests();
  const { downloadId, acquisitionId, affectedMediaIds: ids } = item;
  const labels = useLabels(props);
  const current = selection?.selected.find((row) => row.mediaId === item.mediaId);

  const scope = new Set(ids);
  const valid =
    scope.has(item.mediaId) &&
    scope.size === ids.length &&
    current?.downloadId === downloadId &&
    current?.acquisitionId === acquisitionId &&
    current.affectedMediaIds.length === ids.length &&
    new Set(current.affectedMediaIds).size === ids.length &&
    current.affectedMediaIds.every((key) => scope.has(key));

  const pack = ids.length > 1;
  const description = !downloadId
    ? "Crabber will stop looking for the items below for everyone."
    : pack
      ? `These ${ids.length} episodes share one download. Deleting it removes all of them from the shared library.`
      : "This deletes the file from the shared library for everyone.";

  return (
    <AlertDialog
      title={!downloadId ? "Cancel request?" : pack ? "Delete entire pack?" : "Delete download?"}
      description={description}
      confirmLabel={!downloadId ? "Cancel request" : pack ? "Delete pack" : "Delete download"}
      confirmDisabled={!ready || !valid || !labels.isSuccess}
      onDismiss={() => review(undefined)}
      onConfirm={() => {
        if (!valid || !ready || !labels.isSuccess) return;
        change(
          downloadId
            ? { kind: "delete", id: downloadId, mediaIds: ids }
            : { kind: "cancel", id: acquisitionId },
        );
      }}
    >
      {!valid || labels.isError ? (
        <span role="alert">Couldn’t verify all affected titles. Close and try again.</span>
      ) : labels.isPending ? (
        <span role="status">Checking affected episodes…</span>
      ) : (
        <ul className={styles.affected}>
          {labels.data.map(({ id, label }) => (
            <li key={id}>{label}</li>
          ))}
        </ul>
      )}
    </AlertDialog>
  );
}
