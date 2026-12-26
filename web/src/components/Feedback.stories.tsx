import type { Meta, StoryObj } from "@storybook/react";
import { ArrowDownToLine, Check, CircleAlert, Clock, HardDrive } from "lucide-react";
import { Board, Row } from "../../.storybook/Board";
import { Badge } from "./Badge/Badge";
import styles from "./Feedback.stories.module.css";
import { Progress } from "./Progress/Progress";
import { Skeleton } from "./Skeleton/Skeleton";

export default { title: "Controls/Feedback" } satisfies Meta;

export const Overview: StoryObj = {
  render: () => (
    <Board title="Media states">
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
