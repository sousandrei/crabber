import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../../api/context";
import { Checkbox } from "../../../components/Choice/Checkbox";
import { RequestError } from "../../../components/RequestState";
import { Skeleton } from "../../../components/Skeleton/Skeleton";
import { useFileSizes } from "../../capacity/queries";
import { bytes } from "../../capacity/sizes";
import { facts } from "../MediaFacts";
import { useTitleRequests } from "../options/Requests";
import styles from "./SeasonList.module.css";

const format = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeZone: "UTC" });
function airDate(value?: string) {
  if (!value) return;
  const time = Date.parse(value);
  return Number.isFinite(time) ? format.format(time) : undefined;
}

type Props = {
  id: string;
  picked?: "all" | Set<string>;
  disabled: boolean;
  removed: ReadonlySet<string>;
  onRemove: (id: string, checked: boolean) => void;
  onPick: (available: string[], episode: string, checked: boolean) => void;
};

export function EpisodeChoices({ id, picked, removed, onRemove, disabled, onPick }: Props) {
  const { api, adult } = useSession();
  const { selection, choosing } = useTitleRequests();
  const files = useFileSizes(selection?.selected.map((row) => row.mediaId) ?? []);
  const result = useQuery({
    queryKey: ["episodes", id, adult],
    queryFn: ({ signal }) => api.discovery.listEpisodes({ adult, parentId: id }, { signal }),
  });
  if (result.isPending) return <Skeleton height="5rem" />;
  if (!result.data)
    return (
      <RequestError
        title="Can’t load episodes"
        pending={result.isFetching}
        retry={result.refetch}
      />
    );
  const episodes = result.data.episodes
    .flatMap(({ title, position }) => (title?.id ? [{ title, id: title.id, position }] : []))
    .sort((a, b) => (a.position ?? Infinity) - (b.position ?? Infinity));
  if (!episodes.length) return <p role="status">No episodes listed yet.</p>;

  const selected = new Map(selection?.selected.map((row) => [row.mediaId, row]));
  const available = episodes.map((row) => row.id).filter((key) => !selected.has(key));
  return (
    <ol className={styles.episodes}>
      {episodes.map(({ title, id, position }) => {
        const item = selected.get(id);
        const removing = removed.has(id);
        const file = files.get(id);
        const detail = [
          airDate(title.releases?.aired),
          facts(title).runtime,
          file && item?.downloadId === file.downloadId ? bytes(file.bytes) : undefined,
          item?.requiredBytes !== undefined
            ? `${bytes(item.requiredBytes)} needed for this request`
            : undefined,
          removing
            ? "Marked for removal"
            : item &&
              (item.downloadId
                ? item.affectedMediaIds.length > 1
                  ? `Pack of ${item.affectedMediaIds.length} episodes`
                  : "Individual download"
                : "Requested"),
        ]
          .filter(Boolean)
          .join(" · ");
        return (
          <li key={id} className={choosing ? styles.choiceRow : styles.row}>
            {choosing && (
              <div className={styles.check}>
                <Checkbox
                  hideLabel
                  label={`Select episode ${position ?? ""} ${title.displayTitle}`}
                  checked={item ? !removing : picked === "all" || !!picked?.has(id)}
                  disabled={disabled}
                  onCheckedChange={(checked) =>
                    item ? onRemove(id, checked) : onPick(available, id, checked)
                  }
                />
              </div>
            )}
            <span className={styles.number}>
              {position != null && String(position).padStart(2, "0")}
            </span>
            <div className={styles.info}>
              <strong>{title.displayTitle}</strong>
              {detail && <div className={styles.detail}>{detail}</div>}
            </div>
          </li>
        );
      })}
    </ol>
  );
}
