import type { Meta, StoryObj } from "@storybook/react";
import { ArrowDownToLine, Check, CircleAlert, Clock, HardDrive } from "lucide-react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "../Feedback.stories.module.css";
import { Badge } from "./Badge";
export default { title: "Components/Feedback/Badge", component: Badge } satisfies Meta<
  typeof Badge
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Badge">
      <Row title="Badges">
        <div className={styles.badges}>
          <Badge icon={Clock}>Waiting</Badge>
          <Badge tone="accent" icon={ArrowDownToLine}>
            Downloading
          </Badge>
          <Badge tone="success" icon={Check}>
            Ready
          </Badge>
          <Badge tone="warning" icon={HardDrive}>
            Low storage
          </Badge>
          <Badge tone="danger" icon={CircleAlert}>
            Failed
          </Badge>
        </div>
      </Row>
    </Board>
  ),
};
