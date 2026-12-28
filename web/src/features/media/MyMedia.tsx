import { useInfiniteQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Clapperboard } from "lucide-react";
import { useContext, useMemo, useState } from "react";
import { useSession } from "../../api/context";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import type { Download } from "../../api/generated/crabber/v1/download_pb";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { RequestError } from "../../components/RequestState";
import { SegmentedControl } from "../../components/SegmentedControl/SegmentedControl";
import { DownloadContext } from "../activity/useDownloads";
import { FreeSpace } from "../capacity/Capacity";
import { useFileSizes } from "../capacity/queries";
import { LibraryCard } from "./LibraryCard";
import styles from "./MyMedia.module.css";
import { PendingPosters } from "./PosterGrid";

const filters = [
  { value: "all", label: "All" },
  { value: "movies", label: "Movies" },
  { value: "series", label: "Series" },
] as const;
const kinds = {
  all: TitleKind.UNSPECIFIED,
  scenes: TitleKind.SCENE,
  movies: TitleKind.MOVIE,
  series: TitleKind.SERIES,
};

export function MyMedia() {
  const { api, adult } = useSession();
  const [filter, setFilter] = useState<keyof typeof kinds>("all");
  const { snapshot, failed } = useContext(DownloadContext);
  const transfers = useMemo(() => {
    const index = new Map<string, Download>();
    for (const job of snapshot?.downloads ?? []) {
      for (const id of job.mediaIds) index.set(id, job);
    }
    return index;
  }, [snapshot]);

  const query = useInfiniteQuery({
    queryKey: ["selections", "library", adult, filter],
    initialPageParam: "",
    queryFn: ({ signal, pageParam }) =>
      api.selections.listLibrary({ adult, afterId: pageParam, kind: kinds[filter] }, { signal }),
    getNextPageParam: (page) => page.nextAfterId,
  });
  const items = query.data?.pages.flatMap((page) => page.entries) ?? [];

  const files = useFileSizes(items.flatMap((entry) => entry.mediaIds));
  return (
    <>
      <header className={styles.heading}>
        <div>
          <h1>My Media</h1>
          <FreeSpace />
        </div>
        <SegmentedControl
          label="Media type"
          value={filter}
          options={adult ? [...filters, { value: "scenes", label: "Scenes" }] : filters}
          onValueChange={setFilter}
        />
      </header>
      {query.isPending ? (
        <PendingPosters />
      ) : !query.data ? (
        <RequestError
          title="Can’t load My Media"
          pending={query.isFetching}
          retry={query.refetch}
        />
      ) : !items.length ? (
        <ContentState
          icon={Clapperboard}
          title={filter === "all" ? "Your library is empty" : `No ${filter} yet`}
          description="Titles requested by anyone on this server appear here."
          action={
            <Link to="/" state={{ adultCatalog: adult }}>
              Browse titles
            </Link>
          }
        />
      ) : (
        <>
          {(failed || snapshot?.unavailable) && (
            <p role="status">Some download updates are unavailable.</p>
          )}
          <ul className={styles.grid}>
            {items.map((entry) => (
              <LibraryCard
                key={entry.title?.id}
                entry={entry}
                transfers={transfers}
                files={files}
              />
            ))}
          </ul>
          {query.hasNextPage && (
            <div className={styles.more}>
              <Button pending={query.isFetchingNextPage} onClick={() => query.fetchNextPage()}>
                {query.isFetchNextPageError ? "Try again" : "Load more"}
              </Button>
            </div>
          )}
        </>
      )}
    </>
  );
}
