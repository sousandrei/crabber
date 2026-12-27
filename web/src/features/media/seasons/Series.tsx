import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../../api/context";
import { TitleKind, type TitleMember } from "../../../api/generated/crabber/v1/discovery_pb";
import { Accordion } from "../../../components/Expansion/Accordion";
import { RequestError } from "../../../components/RequestState";
import { Skeleton } from "../../../components/Skeleton/Skeleton";
import { facts } from "../MediaFacts";
import styles from "./SeasonList.module.css";

function ordered(members: TitleMember[]) {
  return members
    .flatMap(({ title, position }) => (title?.id ? [{ title, position, id: title.id }] : []))
    .sort((a, b) => (a.position ?? Infinity) - (b.position ?? Infinity));
}

export function Episodes({ id }: { id: string }) {
  const { api } = useSession();
  const result = useQuery({
    queryKey: ["episodes", id],
    queryFn: ({ signal }) => api.discovery.listEpisodes({ parentId: id }, { signal }),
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
  const episodes = ordered(result.data.episodes);
  if (!episodes.length) return <p role="status">No episodes listed yet.</p>;
  return (
    <ol className={styles.episodes}>
      {episodes.map(({ title, position }) => {
        const detail = [title.releases?.aired, facts(title).runtime].filter(Boolean).join(" · ");
        return (
          <li key={title.id} className={styles.row}>
            <span className={styles.number}>
              {position != null && String(position).padStart(2, "0")}
            </span>
            <a href={`/title/${title.id}`} className={styles.info}>
              <strong>{title.displayTitle}</strong>
              {detail && <div className={styles.detail}>{detail}</div>}
            </a>
          </li>
        );
      })}
    </ol>
  );
}

export function Series({ id }: { id: string }) {
  const { api } = useSession();
  const result = useQuery({
    queryKey: ["seasons", id],
    queryFn: ({ signal }) => api.discovery.listSeasons({ seriesId: id }, { signal }),
  });
  if (result.isPending) return <Skeleton height="4rem" />;
  if (!result.data)
    return (
      <RequestError title="Can’t load seasons" pending={result.isFetching} retry={result.refetch} />
    );

  const seasons = ordered(result.data.seasons);
  const first =
    seasons.find(({ title, position }) => title.kind !== TitleKind.SPECIALS && position !== 0) ??
    seasons[0];
  if (!first) return <Episodes id={id} />;
  return (
    <div className={styles.seasons}>
      <Accordion
        defaultValue={[first.id]}
        items={seasons.map(({ title, id }) => ({
          value: id,
          label: <span className={styles.summary}>{title.displayTitle}</span>,
          content: <Episodes id={id} />,
        }))}
      />
    </div>
  );
}
