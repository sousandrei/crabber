import type { Meta, StoryObj } from "@storybook/react";
import { ArrowDownToLine, Check } from "lucide-react";
import { useEffect, useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Badge } from "../Badge/Badge";
import { Button } from "../Button/Button";
import { Progress } from "../Progress/Progress";
import { Skeleton } from "../Skeleton/Skeleton";
import { Popover } from "./Popover";
import styles from "./Popover.stories.module.css";

export default { title: "Components/Overlays/Popover", component: Popover } satisfies Meta<
  typeof Popover
>;

const downloads = [
  { name: "Dune", detail: "Movie · 4K", start: 72 },
  { name: "The Bear", detail: "Season 1 · 1080p", start: 34 },
];

function Loading() {
  return (
    <ul className={styles.list} aria-label="Loading downloads" aria-busy="true">
      {downloads.map(({ name }, i) => (
        <li key={name}>
          <div className={styles.line}>
            <Skeleton width={i === 0 ? 60 : 92} />
            <Skeleton width={38} height={14} />
          </div>
          <div className={styles.detail}>
            <Skeleton height={12} width={i === 0 ? 85 : 125} />
          </div>
          <Skeleton height={6} />
        </li>
      ))}
    </ul>
  );
}

function Preview() {
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    const timer = setTimeout(() => setLoading(false), 850);
    return () => clearTimeout(timer);
  }, []);
  return loading ? <Loading /> : <Activity />;
}

function Activity() {
  const [elapsed, setElapsed] = useState(0);

  useEffect(() => {
    if (downloads.every(({ start }) => start + elapsed >= 100)) return;
    const timer = setTimeout(() => setElapsed(elapsed + 1), 1000);
    return () => clearTimeout(timer);
  }, [elapsed]);

  return (
    <ul className={styles.list}>
      {downloads.map(({ name, detail, start }) => {
        const percent = Math.min(100, start + elapsed);
        return (
          <li key={name}>
            <div className={styles.line}>
              <strong>{name}</strong>
              {percent === 100 ? (
                <Badge tone="success" icon={Check}>
                  Complete
                </Badge>
              ) : (
                <span className={styles.percent}>{percent}%</span>
              )}
            </div>
            <div className={styles.detail}>{detail}</div>
            <Progress label={name} value={percent} />
          </li>
        );
      })}
    </ul>
  );
}

function Example({ empty = false }: { empty?: boolean }) {
  return (
    <Board title="Popover">
      <Row title="Download preview">
        <Popover
          title="Downloads"
          trigger={
            <Button variant="secondary">
              <ArrowDownToLine aria-hidden />
              Activity
            </Button>
          }
        >
          {empty ? <div className={styles.detail}>No active downloads.</div> : <Preview />}
        </Popover>
      </Row>
      <p>
        {empty
          ? "Open Activity to see an empty queue."
          : "Progress is simulated. Reopen Activity to replay the downloads."}
      </p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Example /> };
export const Empty: StoryObj = { render: () => <Example empty /> };
