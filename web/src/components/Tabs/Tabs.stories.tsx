import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import { Tabs } from "./Tabs";
export default { title: "Components/Navigation/Tabs", component: Tabs } satisfies Meta<typeof Tabs>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Tabs">
      <Row title="The Bear">
        <Tabs
          label="The Bear"
          items={[
            {
              value: "about",
              label: "Overview",
              content: "A chef returns to Chicago to run his family’s sandwich shop.",
            },
            { value: "episodes", label: "Episodes", content: "Season 1 · 8 episodes" },
            { value: "activity", label: "Activity", content: "Season 1 is ready to watch." },
          ]}
        />
      </Row>
    </Board>
  ),
};
