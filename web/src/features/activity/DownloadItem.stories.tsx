import type { Meta, StoryObj } from "@storybook/react";
import { Board } from "../../../.storybook/Board";
import { DownloadItem } from "./DownloadItem";
import { DownloadExample } from "./DownloadItem.example";

export default { title: "Patterns/Activity/Download Item", component: DownloadItem } satisfies Meta<
  typeof DownloadItem
>;
export const Overview: StoryObj = {
  render: () => (
    <Board title="Downloads">
      <DownloadExample />
    </Board>
  ),
};
export const Mobile: StoryObj = {
  ...Overview,
  parameters: {
    viewport: {
      options: {
        phone: { name: "Phone", styles: { width: "390px", height: "844px" }, type: "mobile" },
      },
    },
  },
  globals: { viewport: { value: "phone", isRotated: false } },
};
