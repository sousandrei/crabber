import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Checkbox } from "./Checkbox";
import styles from "./Choice.stories.module.css";
export default { title: "Components/Inputs/Checkbox", component: Checkbox } satisfies Meta<
  typeof Checkbox
>;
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

export const Overview: StoryObj = {
  render: () => (
    <Board title="Checkbox">
      <Seasons />
    </Board>
  ),
};
export const Disabled: StoryObj = {
  render: () => (
    <Board title="Disabled">
      <Row title="Seasons">
        <div className={styles.group}>
          <Checkbox disabled label="Season 1" checked />
          <Checkbox disabled label="Season 2" checked={false} />
        </div>
      </Row>
    </Board>
  ),
};
