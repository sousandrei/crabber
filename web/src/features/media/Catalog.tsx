import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import type { Title } from "../../api/generated/crabber/v1/discovery_pb";
import { Loading, RequestError } from "../../components/RequestState";
import { useImage } from "./CatalogArtwork";
import { TitleDetails } from "./TitleDetails";

export function facts(title: Title) {
  const minutes = Math.round((title.runtimeSeconds ?? 0) / 60);
  return {
    title: title.displayTitle,
    year: title.year,
    rating: title.rating,
    runtime: minutes
      ? new Intl.NumberFormat(undefined, { style: "unit", unit: "minute" }).format(minutes)
      : undefined,
  };
}

export function Details({ id }: { id: string }) {
  const { api } = useSession();
  const details = useQuery({
    queryKey: ["title", id],
    queryFn: ({ signal }) => api.discovery.getTitle({ id }, { signal }),
  });
  const title = details.data?.title;
  const { url } = useImage(title);
  if (details.isPending) return <Loading />;
  if (!title)
    return (
      <RequestError
        title="Can’t load this title"
        pending={details.isFetching}
        retry={details.refetch}
      />
    );
  const watch = details.data?.watchUrl;
  return (
    <>
      <title>{`${title.displayTitle} · Crabber`}</title>
      <TitleDetails
        {...facts(title)}
        synopsis={title.synopsis}
        src={url}
        actions={
          watch && /^https?:\/\//i.test(watch) ? <a href={watch}>Watch on Jellyfin</a> : null
        }
      />
    </>
  );
}
