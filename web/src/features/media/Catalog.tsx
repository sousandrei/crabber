import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import { Loading, RequestError } from "../../components/RequestState";
import { useImage } from "./CatalogArtwork";
import { facts } from "./MediaFacts";
import { Episodes, Series } from "./seasons/Series";
import { TitleDetails } from "./TitleDetails";

export function Details({ id }: { id: string }) {
  const { api } = useSession();
  const details = useQuery({
    queryKey: ["title", id],
    queryFn: ({ signal }) => api.discovery.getTitle({ id }, { signal }),
  });
  const title = details.data?.title;
  const { url, loading } = useImage(title);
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
  const season = title.kind === TitleKind.SEASON || title.kind === TitleKind.SPECIALS;
  const watch = details.data?.watchUrl;
  return (
    <>
      <title>{`${title.displayTitle} · Crabber`}</title>
      <TitleDetails
        {...facts(title)}
        loadingArtwork={loading}
        synopsis={title.synopsis}
        src={url}
        actions={
          watch && /^https?:\/\//i.test(watch) ? <a href={watch}>Watch on Jellyfin</a> : null
        }
      />
      {series && <Series key={id} id={id} />}
      {season && <Episodes id={id} />}
    </>
  );
}
