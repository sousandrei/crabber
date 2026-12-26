import type { Meta, StoryObj } from "@storybook/react";
import { ArrowDownToLine, Check } from "lucide-react";
import { useEffect, useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Button } from "../Button/Button";
import { Popover } from "./Popover";
import styles from "./Popover.stories.module.css";

export default { title: "Controls/Popover", component: Popover } satisfies Meta<typeof Popover>;

const downloads = [
  { name: "Dune", detail: "Movie · 4K", start: 72 },
  { name: "The Bear", detail: "Season 1 · 1080p", start: 34 },
];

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
                <span className={styles.done}>
                  <Check aria-hidden size={16} />
                  Complete
                </span>
              ) : (
                <span>{percent}%</span>
              )}
            </div>
            <div className={styles.detail}>{detail}</div>
            <progress className={styles.progress} aria-label={name} value={percent} max={100} />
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
          {empty ? <div className={styles.detail}>No active downloads.</div> : <Activity />}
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
