import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Checkbox } from "./Checkbox";
import styles from "./Choice.stories.module.css";
import { RadioGroup } from "./RadioGroup";
import { Switch } from "./Switch";

export default { title: "Controls/Choices" } satisfies Meta;

const seasons = [1, 2, 3];
function Seasons() {
  const [selected, setSelected] = useState([2, 3]);
  return (
    <Row title="Seasons">
      <div className={styles.group}>
        <Checkbox
          label="All seasons"
          checked={selected.length === seasons.length}
          indeterminate={selected.length > 0 && selected.length < seasons.length}
          onCheckedChange={(all) => setSelected(all ? seasons : [])}
        />
        <div className={styles.nested}>
          {seasons.map((season) => (
            <Checkbox
              key={season}
              label={`Season ${season}`}
              checked={selected.includes(season)}
              onCheckedChange={(checked) =>
                setSelected((current) =>
                  checked ? [...current, season] : current.filter((n) => n !== season),
                )
              }
            />
          ))}
        </div>
      </div>
    </Row>
  );
}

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
    <Board title="Choices">
      <Seasons />
      <Policy />
      <Override />
    </Board>
  ),
};

export const Disabled: StoryObj = {
  render: () => (
    <Board title="Disabled choices">
      <Row title="Seasons">
        <div className={styles.group}>
          <Checkbox disabled label="Season 1" checked />
          <Checkbox disabled label="Season 2" checked={false} />
        </div>
      </Row>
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
      <Row title="Title override">
        <div className={styles.group}>
          <Switch label="Keep forever" disabled checked />
        </div>
      </Row>
    </Board>
  ),
};
