import type { ReactNode } from "react";
import styles from "./Connections.module.css";
import { Source } from "./LibrarySettings";
export function Row({
  name,
  detail,
  configured,
  changed,
  lock,
  children,
}: {
  name: string;
  detail?: string;
  configured?: boolean;
  changed?: boolean;
  lock?: string;
  children?: ReactNode;
}) {
  return (
    <div className={styles.row}>
      <div>
        <h3>
          {name}
          {changed ? (
            <small>Unsaved</small>
          ) : configured ? (
            <small className={styles.configured}>Configured</small>
          ) : null}
        </h3>
        {detail && <p>{detail}</p>}
        <Source source={lock} />
      </div>
      {!lock && children}
    </div>
  );
}
