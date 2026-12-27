import type { Meta, StoryObj } from "@storybook/react";
import { TitleDetails } from "./TitleDetails";
import { TitleExample } from "./TitleDetails.example";
import styles from "./TitleDetails.stories.module.css";

export default { title: "Patterns/Media/Title Details", component: TitleDetails } satisfies Meta<
  typeof TitleDetails
>;
function Preview({ title }: { title?: string }) {
  return (
    <main className={styles.page}>
      <TitleExample title={title} />
    </main>
  );
}
export const Overview: StoryObj = { render: () => <Preview /> };
export const Mobile: StoryObj = {
  parameters: {
    viewport: {
      options: {
        phone: { name: "Phone", styles: { width: "390px", height: "844px" }, type: "mobile" },
      },
    },
  },
  globals: { viewport: { value: "phone", isRotated: false } },
  render: () => <Preview />,
};
export const LongTitle: StoryObj = {
  render: () => <Preview title="Sirocco and the Last Train Across the Desert" />,
};
