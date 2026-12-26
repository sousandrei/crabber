import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "../Feedback.stories.module.css";
import { Progress } from "./Progress";
export default { title: "Components/Feedback/Progress", component: Progress } satisfies Meta<
  typeof Progress
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Progress">
      <Row title="Progress">
        <div className={styles.samples}>
          {[
            { label: "Searching", value: null },
            { label: "Downloading", value: 72 },
            { label: "Complete", value: 100 },
          ].map(({ label, value }) => (
            <div key={label}>
              <div className={styles.line}>
                {label}
                {value !== null && <span>{value}%</span>}
              </div>
              <Progress label={label} value={value} />
            </div>
          ))}
        </div>
      </Row>
    </Board>
  ),
};
