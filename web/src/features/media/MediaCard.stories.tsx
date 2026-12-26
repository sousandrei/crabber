import type { Meta, StoryObj } from "@storybook/react";
import { titles } from "../../../.storybook/artwork/titles";
import { Board } from "../../../.storybook/Board";
import { MediaCard } from "./MediaCard";
import styles from "./MediaCard.stories.module.css";

export default { title: "Patterns/Media/Media Card", component: MediaCard } satisfies Meta<
  typeof MediaCard
>;

function Cards({ poster = false }: { poster?: boolean }) {
  return (
    <div className={poster ? styles.posters : styles.wide}>
      {titles.map((item) => (
        <MediaCard key={item.title} {...item} href={item.src} format={poster ? "poster" : "wide"} />
      ))}
    </div>
  );
}

export const Overview: StoryObj = {
  render: () => (
    <Board title="Media cards">
      <section className={styles.group}>
        <h2>Widescreen</h2>
        <Cards />
      </section>
      <section className={styles.group}>
        <h2>Posters</h2>
        <Cards poster />
      </section>
      <p>Choose a title to open its artwork.</p>
    </Board>
  ),
};

export const Corners: StoryObj = {
  render: () => (
    <Board title="Poster corners">
      <section className={styles.group}>
        <h2>Soft · 20px</h2>
        <Cards poster />
      </section>
      <section className={styles.group}>
        <h2>Sharper · 8px</h2>
        <div className={styles.sharp}>
          <Cards poster />
        </div>
      </section>
    </Board>
  ),
};
