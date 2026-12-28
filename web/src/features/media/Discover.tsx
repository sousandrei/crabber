import { useQuery } from "@tanstack/react-query";
import { Clapperboard } from "lucide-react";
import { useSession } from "../../api/context";
import { HomepageFeed } from "../../api/generated/crabber/v1/discovery_pb";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";
import styles from "./Discover.module.css";
import { MediaCarousel } from "./MediaCarousel";
import { PosterGrid, poster } from "./PosterGrid";
import { Spotlight } from "./Spotlight";

const feeds = {
  [HomepageFeed.TRENDING_ANIME]: "Trending anime",
  [HomepageFeed.UPCOMING_ANIME]: "Upcoming anime",
  [HomepageFeed.UNSPECIFIED]: "Discover",
  [HomepageFeed.TRENDING_MOVIES]: "Trending movies",
  [HomepageFeed.TRENDING_SERIES]: "Trending series",
  [HomepageFeed.UPCOMING_MOVIES]: "Upcoming movies",
  [HomepageFeed.UPCOMING_SERIES]: "Upcoming series",
};

function slug(feed: HomepageFeed) {
  return feeds[feed].toLowerCase().replaceAll(" ", "-");
}

export function Discover({ collection }: { collection?: string }) {
  const { api, adult } = useSession();
  const home = useQuery({
    queryKey: ["home", adult],
    queryFn: ({ signal }) => api.discovery.getHomepage({ adult }, { signal }),
  });
  if (home.isPending) return <Loading />;
  const rows = home.data?.rows
    .filter((item) => item.titles.length && (!collection || slug(item.feed) === collection))
    .sort((a, b) => a.feed - b.feed);
  const failed = home.data?.rows.some((item) => item.status?.unavailable.length);
  if (!rows || (!adult && !rows.length && failed))
    return (
      <RequestError title="Can’t load Discover" pending={home.isFetching} retry={home.refetch} />
    );
  if (adult && !rows.length)
    return (
      <ContentState
        icon={Clapperboard}
        title="Adult catalog"
        description="Use Search to find adult movies, scenes and anime. Select 18+ again to return to Discover."
      />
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
        <PosterGrid titles={first.titles} />
      </>
    );
  return (
    <>
      {failed && <p role="status">Some collections are unavailable.</p>}
      {adult ? (
        <header className={styles.catalog}>
          <h1 className={styles.title}>Adult catalog</h1>
          <p>Search for movies, scenes and anime.</p>
        </header>
      ) : (
        <Spotlight rows={rows} />
      )}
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
