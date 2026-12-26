import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";
import { Board, Row } from "../../../.storybook/Board";
import { Dialog } from "./Dialog";
import { DownloadOptions } from "./DownloadOptions.example";
export default { title: "Components/Overlays/Dialog", component: Dialog } satisfies Meta<
  typeof Dialog
>;
function Examples() {
  const [message, setMessage] = useState("Preview only. No files will be downloaded or deleted.");
  return (
    <Board title="Dialog">
      <Row title="Dialog">
        <DownloadOptions report={setMessage} />
      </Row>

      <p role="status">{message}</p>
    </Board>
  );
}

export const Overview: StoryObj = { render: () => <Examples /> };
