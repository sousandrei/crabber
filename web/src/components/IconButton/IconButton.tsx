import { Button } from "@base-ui/react/button";
import type { LucideIcon } from "lucide-react";
import styles from "./IconButton.module.css";

type IconButtonProps = Omit<
  Button.Props,
  "children" | "aria-label" | "render" | "nativeButton" | "className"
> & {
  label: string;
  icon: LucideIcon;
};

export function IconButton({ label, icon: Icon, ...props }: IconButtonProps) {
  return (
    <Button title={label} {...props} aria-label={label} className={styles.button}>
      <Icon size={20} strokeWidth={1.8} aria-hidden />
    </Button>
  );
}
