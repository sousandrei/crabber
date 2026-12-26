import type { LucideIcon } from "lucide-react";
import styles from "./Badge.module.css";

type BadgeProps = {
  tone?: "neutral" | "accent" | "success" | "warning" | "danger";
  icon?: LucideIcon;
  children: string;
};

export function Badge({ tone = "neutral", icon: Icon, children }: BadgeProps) {
  return (
    <span className={styles.badge} data-tone={tone}>
      {Icon && <Icon aria-hidden size={14} strokeWidth={2.25} />}
      {children}
    </span>
  );
}
