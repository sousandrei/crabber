import type { Meta, StoryObj } from "@storybook/react";
import { Clapperboard, SearchX } from "lucide-react";
import { useState } from "react";
import { movies, series } from "../../../.storybook/artwork/feeds";
import { Board } from "../../../.storybook/Board";
import { MediaCarousel } from "../../features/media/MediaCarousel";
import { Button } from "../Button/Button";
import { SearchInput } from "../Input/SearchInput";
import { ContentState } from "./ContentState";
import { RetryExample } from "./ContentState.example";

export default { title: "Patterns/Feedback/Content State", component: ContentState } satisfies Meta<
  typeof ContentState
>;

function Library() {
  const [discover, setDiscover] = useState(false);
  return (
    <Board title={discover ? "Discover" : "My Media"}>
      {discover ? (
        <>
          <MediaCarousel title="Trending movies" items={movies} />
          <MediaCarousel title="Trending series" items={series} />
        </>
      ) : (
        <ContentState
          icon={Clapperboard}
          title="Your library is empty"
          description="Movies and series you download will appear here."
          action={<Button onClick={() => setDiscover(true)}>Browse titles</Button>}
        />
      )}
    </Board>
  );
}

function Search() {
  const [query, setQuery] = useState("");
  const matches = [...movies, ...series].filter((item) =>
    item.title.toLowerCase().includes(query.toLowerCase()),
  );
  return (
    <Board title="Search">
      <SearchInput
        label="Search titles"
        placeholder="Search movies and series"
        onSearch={setQuery}
      />
      {matches.length ? (
        <MediaCarousel title={query ? "Results" : "Explore titles"} items={matches} />
      ) : (
        <ContentState
          icon={SearchX}
          title={`No results for “${query}”`}
          description="Check the spelling or try a shorter title."
        />
      )}
    </Board>
  );
}

export const Empty: StoryObj = { render: () => <Library /> };
export const ConnectionError: StoryObj = {
  render: () => (
    <Board title="Downloads">
      <RetryExample />
    </Board>
  ),
};
export const SearchResults: StoryObj = { render: () => <Search /> };
