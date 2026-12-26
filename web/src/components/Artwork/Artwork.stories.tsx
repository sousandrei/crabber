import type { Meta, StoryObj } from "@storybook/react";
import { titles } from "../../../.storybook/artwork/titles";
import { Board, Row } from "../../../.storybook/Board";
import { Skeleton } from "../Skeleton/Skeleton";
import { Artwork } from "./Artwork";
import styles from "./Artwork.stories.module.css";

export default { title: "Components/Media/Artwork", component: Artwork } satisfies Meta<
  typeof Artwork
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Artwork">
      <Row title="Landscape">
        <div className={styles.frame}>
          <Artwork src={titles[1].src} alt="Waves breaking against a rock at sea" />
        </div>
      </Row>
      <Row title="Poster">
        <div className={styles.poster}>
          <Artwork format="poster" src={titles[2].src} alt="June in the afternoon sun" />
        </div>
      </Row>
      <Row title="Loading">
        <div className={styles.frame} role="status" aria-label="Loading artwork">
          <Skeleton height="100%" borderRadius={20} />
        </div>
      </Row>
      <Row title="Unavailable">
        <div className={styles.frame}>
          <Artwork alt="Artwork unavailable" />
        </div>
      </Row>
    </Board>
  ),
};
