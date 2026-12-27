import type { Meta, StoryObj } from "@storybook/react";
import { titles } from "../../../../.storybook/artwork/titles";
import { ToastProvider } from "../../../components/Toast/Toast";
import { TitleDetails } from "../TitleDetails";
import { SeasonList } from "./SeasonList";
import { SeasonExample } from "./SeasonList.example";
import styles from "./SeasonList.stories.module.css";

export default { title: "Patterns/Media/Season List", component: SeasonList } satisfies Meta<
  typeof SeasonList
>;
function Preview() {
  return (
    <ToastProvider>
      <main className={styles.page}>
        <TitleDetails
          {...titles[3]}
          synopsis="A diplomat returns to Rome to lead a divided committee. His first vote could expose a deal he made twenty years ago."
          actions={
            <a className={styles.jump} href="#episodes">
              2 seasons · 9 episodes
            </a>
          }
        />
        <section id="episodes" className={styles.episodes}>
          <h2>Episodes</h2>
          <SeasonExample />
        </section>
      </main>
    </ToastProvider>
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
