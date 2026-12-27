import type { CSSProperties, ReactNode } from "react";
import styles from "./Setup.module.css";

export function SetupPage({
  step,
  total = 6,
  title,
  description,
  children,
}: {
  step: number;
  total?: number;
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <main className={styles.page}>
      <title>{`${title} · Crabber setup`}</title>
      <div
        aria-hidden
        className={styles.art}
        style={{ "--artwork": "url('/signin-background')" } as CSSProperties}
      />
      <section className={styles.panel} aria-labelledby="setup-title">
        <div className={styles.brand}>
          <img src="/crabber.svg" alt="" width="40" height="40" />
          Crabber
        </div>
        <div className={styles.steps}>
          Step {step} of {total}
          <progress aria-label="Setup progress" max={total} value={step} />
        </div>
        <div key={step} className={styles.content}>
          <h1 id="setup-title" tabIndex={-1}>
            {title}
          </h1>
          <p className={styles.description}>{description}</p>
          {children}
        </div>
      </section>
    </main>
  );
}
