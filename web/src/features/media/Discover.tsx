import { useQuery } from "@tanstack/react-query";
import { Clapperboard } from "lucide-react";
import { useSession } from "../../api/context";
import { HomepageFeed, type Title } from "../../api/generated/crabber/v1/discovery_pb";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import { facts } from "./Catalog";
import { CatalogArtwork } from "./CatalogArtwork";
import styles from "./Discover.module.css";
import { MediaCard } from "./MediaCard";
import { MediaCarousel } from "./MediaCarousel";
import { Spotlight } from "./Spotlight";

const feeds = {
  [HomepageFeed.UNSPECIFIED]: "Discover",
  [HomepageFeed.TRENDING_MOVIES]: "Trending movies",
  [HomepageFeed.TRENDING_SERIES]: "Trending series",
  [HomepageFeed.UPCOMING_MOVIES]: "Upcoming movies",
  [HomepageFeed.UPCOMING_SERIES]: "Upcoming series",
};

function poster(title: Title) {
  return {
    ...facts(title),
    href: title.id ? `/title/${title.id}` : undefined,
    artwork: <CatalogArtwork title={title} poster />,
  };
}

function slug(feed: HomepageFeed) {
  return feeds[feed].toLowerCase().replaceAll(" ", "-");
}

export function Discover({ collection }: { collection?: string }) {
  const { api } = useSession();
  const home = useQuery({
    queryKey: ["home"],
    queryFn: ({ signal }) => api.discovery.getHomepage({}, { signal }),
  });
  if (home.isPending) return <Loading />;
  const rows = home.data?.rows
    .filter((item) => item.titles.length && (!collection || slug(item.feed) === collection))
    .sort((a, b) => a.feed - b.feed);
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
  const first = rows[0];
  if (collection && first)
    return (
      <>
        <h2 className={styles.title}>{feeds[first.feed]}</h2>
        <div className={styles.grid}>
          {first.titles.map((title) => (
            <MediaCard key={title.id} {...poster(title)} />
          ))}
        </div>
      </>
    );
  return (
    <>
      {failed && <p role="status">Some collections are unavailable.</p>}
      <Spotlight rows={rows} />
      {rows.map((item) => (
        <MediaCarousel
          key={item.feed}
          title={feeds[item.feed]}
          collection={`/collection/${slug(item.feed)}`}
          items={item.titles.map(poster)}
        />
      ))}
    </>
  );
}
