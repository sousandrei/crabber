import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "../Feedback.stories.module.css";
import { Skeleton } from "./Skeleton";
export default { title: "Components/Feedback/Skeleton", component: Skeleton } satisfies Meta<
  typeof Skeleton
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Skeleton">
      <Row title="Skeleton">
        <div className={styles.loading} aria-busy="true">
          <Skeleton height={72} width={120} borderRadius={14} />
          <div>
            <Skeleton width="65%" />
            <Skeleton width="40%" height={12} />
          </div>
        </div>
      </Row>
    </Board>
  ),
};
