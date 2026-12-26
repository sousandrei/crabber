import type { Meta, StoryObj } from "@storybook/react";
import { Board, Row } from "../../../.storybook/Board";
import { Progress } from "../Progress/Progress";
import { Disclosure } from "./Disclosure";
export default { title: "Components/Layout/Disclosure", component: Disclosure } satisfies Meta<
  typeof Disclosure
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Disclosure">
      <Row title="Dune · 2021">
        <div style={{ width: "100%" }}>
          <Progress label="Downloading" value={72} />
          <Disclosure label="Download details">
            1080p · 6.2 of 8.6 GB · About 4 minutes left
          </Disclosure>
        </div>
      </Row>
    </Board>
  ),
};
