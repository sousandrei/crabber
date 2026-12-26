import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import styles from "./Choice.stories.module.css";
import { RadioGroup } from "./RadioGroup";
export default { title: "Components/Inputs/Radio Group", component: RadioGroup } satisfies Meta<
  typeof RadioGroup
>;
const policies = [
  { value: "keep", label: "Keep everything", description: "Only remove downloads manually." },
  {
    value: "balanced",
    label: "Balanced",
    description: "Keep watched titles for 7 days and unwatched titles for 90 days.",
  },
  {
    value: "space",
    label: "Save space",
    description: "Keep watched titles for 24 hours and unwatched titles for 30 days.",
  },
] as const;

function Policy() {
  const [policy, setPolicy] = useState<(typeof policies)[number]["value"]>("balanced");
  return (
    <Row title="Library cleanup">
      <div className={styles.group}>
        <RadioGroup
          label="Library cleanup"
          options={policies}
          value={policy}
          onValueChange={setPolicy}
        />
      </div>
    </Row>
  );
}

export const Overview: StoryObj = {
  render: () => (
    <Board title="Radio group">
      <Policy />
    </Board>
  ),
};
export const Disabled: StoryObj = {
  render: () => (
    <Board title="Disabled">
      <Row title="Library cleanup">
        <div className={styles.group}>
          <RadioGroup
            label="Library cleanup"
            options={policies.map((p) => ({ ...p, disabled: true }))}
            value="keep"
            onValueChange={() => {}}
          />
        </div>
      </Row>
    </Board>
  ),
};
