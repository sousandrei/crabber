import { useQuery } from "@tanstack/react-query";
import { SearchX } from "lucide-react";
import { useSession } from "../../api/context";
import { ContentState } from "../../components/ContentState/ContentState";
import { RequestError } from "../../components/RequestState";
import { PendingPosters, PosterGrid } from "./PosterGrid";
import styles from "./Results.module.css";

export function Results({ query }: { query: string }) {
  const { api, adult } = useSession();
  const results = useQuery({
    queryKey: ["search", query, adult],
    queryFn: ({ signal }) => api.discovery.search({ query, adult }, { signal }),
  });
  const titles = results.data?.titles;
  const partial = Boolean(results.data?.status?.unavailable.length);
  const count = titles?.length ?? 0;
  if (!results.isPending && (!titles || (!count && partial)))
    return (
      <RequestError
        title="Can’t search right now"
        pending={results.isFetching}
        retry={results.refetch}
      />
    );

  if (titles && !count)
    return (
      <ContentState
        icon={SearchX}
        title={`No results for “${query}”`}
        description="Check the spelling or try a shorter title."
      />
    );

  return (
    <section aria-labelledby="results-title">
      <header className={styles.heading}>
        <h2 id="results-title">
          Results for “<bdi>{query}</bdi>”
        </h2>
        <span role="status">
          {titles ? `${count} ${count === 1 ? "title" : "titles"}` : "Searching…"}
        </span>
      </header>
      {partial && <p role="status">Some search providers are unavailable.</p>}
      {titles ? <PosterGrid titles={titles} showKind /> : <PendingPosters />}
    </section>
  );
}
