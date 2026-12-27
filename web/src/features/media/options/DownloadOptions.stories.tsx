import type { Meta, StoryObj } from "@storybook/react";
import { TitleExample } from "../TitleDetails.example";
import styles from "../TitleDetails.stories.module.css";
import { DownloadOptions } from "./DownloadOptions";

export default {
  title: "Patterns/Media/Download Options",
  component: DownloadOptions,
} satisfies Meta<typeof DownloadOptions>;

export const Overview: StoryObj = {
  render: () => (
    <main className={styles.page}>
      <TitleExample />
    </main>
  ),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /Download options/ }));
  },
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
