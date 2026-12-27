import { useQuery } from "@tanstack/react-query";
import { Clapperboard, SearchX } from "lucide-react";
import { useSession } from "../../api/context";
import { HomepageFeed, type Title } from "../../api/generated/crabber/v1/discovery_pb";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { CatalogArtwork, useImage } from "./CatalogArtwork";
import { MediaCarousel } from "./MediaCarousel";
import { TitleDetails } from "./TitleDetails";

const feeds = {
  [HomepageFeed.UNSPECIFIED]: "Discover",
  [HomepageFeed.TRENDING_MOVIES]: "Trending movies",
  [HomepageFeed.TRENDING_SERIES]: "Trending series",
  [HomepageFeed.UPCOMING_MOVIES]: "Upcoming movies",
  [HomepageFeed.UPCOMING_SERIES]: "Upcoming series",
};

function facts(title: Title) {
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

function row(title: Title) {
  return {
    ...facts(title),
    href: title.id ? `/title/${title.id}` : undefined,
    artwork: <CatalogArtwork title={title} />,
  };
}

export function Discover() {
  const { api } = useSession();
  const home = useQuery({
    queryKey: ["home"],
    queryFn: ({ signal }) => api.discovery.getHomepage({}, { signal }),
  });
  if (home.isPending) return <Loading />;
  const rows = home.data?.rows.filter((item) => item.titles.length);
  const failed = home.data?.rows.some((item) => item.status?.unavailable.length);
  if (!rows || (!rows.length && failed))
    return (
      <RequestError title="Can’t load Discover" pending={home.isFetching} retry={home.refetch} />
    );
  if (!rows.length)
    return (
      <ContentState
        icon={Clapperboard}
        title="No featured titles yet"
        description="Search for a movie or series to get started."
      />
    );
  return (
    <>
      {failed && <p role="status">Some collections are unavailable.</p>}
      {rows.map((item) => (
        <MediaCarousel key={item.feed} title={feeds[item.feed]} items={item.titles.map(row)} />
      ))}
    </>
  );
}

export function Results({ query }: { query: string }) {
  const { api } = useSession();
  const results = useQuery({
    queryKey: ["search", query],
    queryFn: ({ signal }) => api.discovery.search({ query }, { signal }),
  });
  if (results.isPending) return <Loading />;
  const failed = results.data?.status?.unavailable.length;
  if (!results.data || (!results.data.titles.length && failed))
    return (
      <RequestError
        title="Can’t search right now"
        pending={results.isFetching}
        retry={results.refetch}
      />
    );
  if (!results.data.titles.length)
    return (
      <ContentState
        icon={SearchX}
        title={`No results for “${query}”`}
        description="Check the spelling or try a shorter title."
      />
    );
  return (
    <>
      {Boolean(failed) && <p role="status">Some search providers are unavailable.</p>}
      <MediaCarousel title={`Results for “${query}”`} items={results.data.titles.map(row)} />
    </>
  );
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
