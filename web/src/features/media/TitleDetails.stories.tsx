import type { Meta, StoryObj } from "@storybook/react";
import { Star } from "lucide-react";
import { titles } from "../../../.storybook/artwork/titles";
import { Artwork } from "../../components/Artwork/Artwork";
import { TitleActions } from "./TitleActions.example";
import styles from "./TitleDetails.stories.module.css";

export default { title: "Patterns/Media/Title Details" } satisfies Meta;
const movie = titles[0];
const layouts = [
  { id: "wide", label: "A · Widescreen" },
  { id: "poster", label: "B · Compact poster" },
  { id: "scene", label: "C · Cinematic" },
] as const;

function Comparison() {
  return (
    <main className={styles.page}>
      <h1>Title details</h1>
      {layouts.map(({ id, label }) => (
        <section className={styles.option} key={id} aria-label={label}>
          <h2>{label}</h2>
          <div className={styles[id]}>
            <div className={styles.art}>
              <Artwork src={movie.src} alt="" format={id === "poster" ? "poster" : "wide"} />
            </div>
            <div className={styles.identity}>
              <h3>{movie.title}</h3>
              <div className={styles.facts}>
                <span>{movie.year}</span>
                <span>1h 52m</span>
                <span>
                  <Star aria-hidden size={15} fill="currentColor" /> 8.2/10
                </span>
              </div>
            </div>
            <p className={styles.synopsis}>
              A desert guide retraces her father’s last expedition when a sandstorm uncovers a
              railway station missing for thirty years.
            </p>
            <div className={styles.actions}>
              <TitleActions />
            </div>
          </div>
        </section>
      ))}
    </main>
  );
}

export const Overview: StoryObj = { render: () => <Comparison /> };
export const Mobile: StoryObj = {
  parameters: {
    viewport: {
      options: {
        phone: { name: "Phone", styles: { width: "390px", height: "844px" }, type: "mobile" },
      },
    },
  },
  globals: { viewport: { value: "phone", isRotated: false } },
  render: () => <Comparison />,
};
