import type { CSSProperties } from "react";
import styles from "./Skeleton.module.css";

type SkeletonProps = Pick<CSSProperties, "width" | "height" | "borderRadius">;

export function Skeleton({ width = "100%", height = "1em", borderRadius = 6 }: SkeletonProps) {
  return (
    <span
      className={styles.placeholder}
      aria-hidden="true"
      style={{ width, height, borderRadius }}
    />
  );
}
