import type { ReactNode } from "react";
import styles from "./Board.module.css";

type SectionProps = { title: string; children: ReactNode };

export function Board({ title, children }: SectionProps) {
  return (
    <main className={styles.board}>
      <header>
        <img src="./crabber.svg" alt="" width="44" height="44" />
        Crabber
      </header>
      <h1>{title}</h1>
      {children}
    </main>
  );
}

export function Row({ title, children }: SectionProps) {
  return (
    <section className={styles.row}>
      <h2>{title}</h2>
      {children}
    </section>
  );
}
