import type { Meta, StoryObj } from "@storybook/react";
import { movies, series } from "../../../.storybook/artwork/feeds";
import { Board } from "../../../.storybook/Board";
import { MediaCarousel } from "./MediaCarousel";

export default { title: "Patterns/Media/Media Carousel", component: MediaCarousel } satisfies Meta<
  typeof MediaCarousel
>;

export const Overview: StoryObj = {
  render: () => (
    <Board title="Media carousel">
      <MediaCarousel title="Trending movies" items={movies} />
      <MediaCarousel title="Trending series" items={series} />
    </Board>
  ),
};

export const ShortList: StoryObj = {
  render: () => (
    <Board title="Short list">
      <MediaCarousel title="Upcoming movies" items={movies.slice(0, 2)} />
    </Board>
  ),
};
