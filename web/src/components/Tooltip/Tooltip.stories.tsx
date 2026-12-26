import type { Meta, StoryObj } from "@storybook/react";
import { ChevronLeft, ChevronRight, Pin, PinOff } from "lucide-react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { IconButton } from "../IconButton/IconButton";
import { Tooltip, TooltipGroup } from "./Tooltip";
import styles from "./Tooltip.stories.module.css";

export default { title: "Components/Overlays/Tooltip", component: Tooltip } satisfies Meta<
  typeof Tooltip
>;

const titles = ["Arrival", "Dune", "The Bear"];

function Examples() {
  const [index, setIndex] = useState(1);
  const [keep, setKeep] = useState(false);
  return (
    <Board title="Tooltips">
      <Row title="Browse titles">
        <TooltipGroup>
          <div className={styles.controls}>
            <Tooltip text="Previous title">
              <IconButton
                label="Previous title"
                icon={ChevronLeft}
                onClick={() => setIndex((index + titles.length - 1) % titles.length)}
              />
            </Tooltip>
            <span aria-live="polite">{titles[index]}</span>
            <Tooltip text="Next title">
              <IconButton
                label="Next title"
                icon={ChevronRight}
                onClick={() => setIndex((index + 1) % titles.length)}
              />
            </Tooltip>
          </div>
        </TooltipGroup>
      </Row>
      <Row title="Keep forever">
        <div className={styles.controls}>
          <span aria-live="polite">{keep ? "Protected" : "Library policy"}</span>
          <Tooltip
            side="bottom"
            text={
              keep
                ? "Use the library cleanup policy again."
                : "Protect this title from automatic cleanup."
            }
          >
            <IconButton
              icon={keep ? PinOff : Pin}
              label="Keep forever"
              aria-pressed={keep}
              onClick={() => setKeep(!keep)}
            />
          </Tooltip>
        </div>
      </Row>
      <p>Hover or tab to a control for a hint. Press Escape to dismiss it.</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };
