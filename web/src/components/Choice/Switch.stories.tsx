import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Choice.stories.module.css";
import { Switch } from "./Switch";
export default { title: "Components/Inputs/Switch", component: Switch } satisfies Meta<
  typeof Switch
>;
function Override() {
  const [keep, setKeep] = useState(false);
  return (
    <Row title="Title override">
      <div className={styles.group}>
        <Switch
          label="Keep forever"
          description={
            keep
              ? "This title is protected from automatic cleanup."
              : "This title follows the library policy."
          }
          checked={keep}
          onCheckedChange={setKeep}
        />
      </div>
    </Row>
  );
}

export const Overview: StoryObj = {
  render: () => (
    <Board title="Switch">
      <Override />
    </Board>
  ),
};
export const Disabled: StoryObj = {
  render: () => (
    <Board title="Disabled">
      <Row title="Title override">
        <div className={styles.group}>
          <Switch label="Keep forever" disabled checked />
        </div>
      </Row>
    </Board>
  ),
};
