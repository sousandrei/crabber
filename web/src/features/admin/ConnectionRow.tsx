import type { ReactNode } from "react";
import styles from "./Connections.module.css";
import { Source } from "./LibrarySettings";
export function Row({
  name,
  heading: Heading = "h3",
  detail,
  configured,
  changed,
  lock,
  children,
}: {
  name: string;
  heading?: "h2" | "h3";
  detail?: string;
  configured?: boolean;
  changed?: boolean;
  lock?: string;
  children?: ReactNode;
}) {
  return (
    <div className={styles.row}>
      <div>
        <Heading>
          {name}
          {changed ? (
            <small>Unsaved</small>
          ) : configured ? (
            <small className={styles.configured}>Configured</small>
          ) : null}
        </Heading>
        {detail && <p>{detail}</p>}
        <Source source={lock} />
      </div>
      {!lock && children}
    </div>
  );
}
