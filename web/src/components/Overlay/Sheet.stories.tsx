import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { DownloadOptions } from "./DownloadOptions.example";
import { Sheet } from "./Sheet";
export default { title: "Components/Overlays/Sheet", component: Sheet } satisfies Meta<
  typeof Sheet
>;
function Examples() {
  const [message, setMessage] = useState("Preview only. No files will be downloaded or deleted.");
  return (
    <Board title="Sheet">
      <Row title="Bottom sheet">
        <DownloadOptions sheet report={setMessage} />
      </Row>
      <p role="status">{message}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };
