import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import { Accordion } from "./Accordion";
export default { title: "Components/Layout/Accordion", component: Accordion } satisfies Meta<
  typeof Accordion
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Accordion">
      <Row title="The Bear">
        <Accordion
          defaultValue={["1"]}
          items={[
            { value: "1", label: "Season 1", content: "8 episodes · Ready to watch" },
            { value: "2", label: "Season 2", content: "10 episodes · Downloading episode 4" },
            { value: "3", label: "Season 3", content: "10 episodes · Available to download" },
          ]}
        />
      </Row>
    </Board>
  ),
};
