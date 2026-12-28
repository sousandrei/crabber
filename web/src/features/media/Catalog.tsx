import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import { Loading, RequestError } from "../../components/RequestState";
import { useImage } from "./CatalogArtwork";
import { facts } from "./MediaFacts";
import { Requests } from "./options/Requests";
import { Series } from "./seasons/Series";
import { TitleActions } from "./TitleActions";
import { TitleDetails } from "./TitleDetails";

export function Details({ id }: { id: string }) {
  const { api, adult } = useSession();
  const details = useQuery({
    queryKey: ["title", id, adult],
    queryFn: ({ signal }) => api.discovery.getTitle({ id, adult }, { signal }),
  });
  const title = details.data?.title;
  const { url, loading } = useImage(title);
  const extras = useQuery({
    queryKey: ["title-extras", id, adult],
    enabled:
      !!title &&
      title.adult === adult &&
      ((adult && title.anime) ||
        [TitleKind.SCENE, TitleKind.MOVIE, TitleKind.SERIES].includes(title.kind)),
    queryFn: ({ signal }) => api.discovery.getTitleExtras({ id, adult }, { signal }),
    staleTime: 30 * 60 * 1000,
    retry: false,
  });
  if (details.isPending) return <Loading />;
  if (!title)
    return (
      <RequestError
        title="Can’t load this title"
        pending={details.isFetching}
        retry={details.refetch}
      />
    );
  const series = title.kind === TitleKind.SERIES;
  const watch = details.data?.watchUrl;
  return (
    <Requests key={id} id={id}>
      <title>{`${title.displayTitle} · Crabber`}</title>
      <TitleDetails
        {...facts(title)}
        extras={extras.data}
        language={title.originalLanguage}
        series={series}
        anime={title.adult && title.anime}
        loadingArtwork={loading}
        synopsis={title.synopsis}
        src={url}
        actions={<TitleActions name={title.displayTitle} id={id} kind={title.kind} watch={watch} />}
      />
      {series && <Series key={id} id={id} />}
    </Requests>
  );
}
