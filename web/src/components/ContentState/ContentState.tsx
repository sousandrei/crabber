import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import styles from "./ContentState.module.css";

type ContentStateProps = {
  icon: LucideIcon;
  title: string;
  description: string;
  tone?: "empty" | "error";
  action?: ReactNode;
};

export function ContentState({
  icon: Icon,
  title,
  description,
  tone = "empty",
  action,
}: ContentStateProps) {
  return (
    <div className={styles.state} data-tone={tone}>
      <div className={styles.frame} aria-hidden>
        <Icon size={34} strokeWidth={1.6} />
      </div>
      <div role="status" className={styles.copy}>
        <strong>{title}</strong>
        <span>{description}</span>
      </div>
      {action}
    </div>
  );
}
