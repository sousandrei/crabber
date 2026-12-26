import type { Meta, StoryObj } from "@storybook/react";
import { ChevronLeft, ChevronRight, Ellipsis, Search, X } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { IconButton } from "./IconButton";
import styles from "./IconButton.stories.module.css";

const meta = { title: "Components/Actions/Icon Button", component: IconButton } satisfies Meta<
  typeof IconButton
>;
export default meta;

const actions = [
  { label: "Previous titles", icon: ChevronLeft },
  { label: "Next titles", icon: ChevronRight },
  { label: "Search", icon: Search },
  { label: "More options", icon: Ellipsis },
  { label: "Close", icon: X },
];

function Examples() {
  const [action, setAction] = useState("Select an icon to preview its action.");
  return (
    <Board title="Icon buttons">
      {[false, true].map((disabled) => {
        const title = disabled ? "Disabled" : "Actions";
        return (
          <Row key={title} title={title}>
            <div className={styles.sample}>
              {actions.map(({ label, icon }) => (
                <IconButton
                  key={label}
                  label={label}
                  icon={icon}
                  disabled={disabled}
                  onClick={() => setAction(label)}
                />
              ))}
            </div>
          </Row>
        );
      })}
      <p aria-live="polite">{action}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };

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
