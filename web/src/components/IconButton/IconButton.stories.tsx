import type { Meta, StoryObj } from "@storybook/react";
import { ChevronLeft, ChevronRight, Ellipsis, Search, X } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { IconButton } from "./IconButton";
import styles from "./IconButton.stories.module.css";

const meta = { title: "Controls/Icon Button", component: IconButton } satisfies Meta<
  typeof IconButton
>;
export default meta;

function Comparison() {
  const [action, setAction] = useState("Select an icon to preview its action.");
  return (
    <Board title="Icon buttons">
      {["A · Circle", "B · Soft square", "C · Borderless"].map((name, index) => (
        <Row key={name} title={name}>
          <div className={styles.sample} data-option={index}>
            <IconButton
              label="Previous titles"
              icon={ChevronLeft}
              onClick={() => setAction("Previous titles")}
            />
            <IconButton
              label="Next titles"
              icon={ChevronRight}
              onClick={() => setAction("Next titles")}
            />
            <IconButton label="Search" icon={Search} onClick={() => setAction("Search")} />
            <IconButton
              label="More options"
              icon={Ellipsis}
              onClick={() => setAction("More options")}
            />
            <IconButton label="Close" icon={X} onClick={() => setAction("Close")} />
          </div>
        </Row>
      ))}
      <p aria-live="polite">{action}</p>
    </Board>
  );
}

export const Compare: StoryObj = { render: () => <Comparison /> };

function Shelf() {
  const [page, setPage] = useState(1);
  return (
    <Board title="Trending movies">
      <Row title={`Page ${page} of 3`}>
        <div className={styles.sample}>
          <IconButton
            label="Previous page"
            icon={ChevronLeft}
            disabled={page === 1}
            onClick={() => setPage(page - 1)}
          />
          <IconButton
            label="Next page"
            icon={ChevronRight}
            disabled={page === 3}
            onClick={() => setPage(page + 1)}
          />
        </div>
      </Row>
    </Board>
  );
}
export const Navigation: StoryObj = { render: () => <Shelf /> };
