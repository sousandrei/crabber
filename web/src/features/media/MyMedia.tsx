import { useInfiniteQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Clapperboard } from "lucide-react";
import { useSession } from "../../api/context";
import { Button } from "../../components/Button/Button";
import { ContentState } from "../../components/ContentState/ContentState";
import { Loading, RequestError } from "../../components/RequestState";

export function MyMedia() {
  const { api } = useSession();
  const query = useInfiniteQuery({
    queryKey: ["selections"],
    initialPageParam: "",
    queryFn: ({ signal, pageParam }) =>
      api.selections.listSelections({ afterId: pageParam }, { signal }),
    getNextPageParam: (page) => page.nextAfterId,
  });
  if (query.isPending) return <Loading />;
  if (!query.data)
    return (
      <RequestError title="Can’t load My Media" pending={query.isFetching} retry={query.refetch} />
    );
  const items = query.data.pages.flatMap((page) => page.selections);
  if (!items.length)
    return (
      <ContentState
        icon={Clapperboard}
        title="Your library is empty"
        description="Movies and series you request will appear here."
        action={<Link to="/">Browse titles</Link>}
      />
    );
  return (
    <>
      <ul>
        {items.map((item) => (
          <li key={item.id}>
            <Link to="/title/$id" params={{ id: item.id }}>
              {item.title}
            </Link>
          </li>
        ))}
      </ul>
      {query.hasNextPage && (
        <Button pending={query.isFetchingNextPage} onClick={() => query.fetchNextPage()}>
          {query.isFetchNextPageError ? "Try again" : "Load more"}
        </Button>
      )}
    </>
  );
}
