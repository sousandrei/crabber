import { Switch as Base } from "@base-ui/react/switch";
import { useId } from "react";
import styles from "./Choice.module.css";

type SwitchProps = Pick<Base.Root.Props, "checked" | "onCheckedChange" | "disabled" | "name"> & {
  label: string;
  description?: string;
};

export function Switch({ label, description, ...props }: SwitchProps) {
  const detailId = useId();

  return (
    <Base.Root
      {...props}
      className={styles.row}
      aria-label={label}
      aria-describedby={description ? detailId : undefined}
    >
      <span>
        {label}
        {description && (
          <span id={detailId} className={styles.detail}>
            {description}
          </span>
        )}
      </span>
      <span className={styles.control}>
        <Base.Thumb className={styles.thumb} />
      </span>
    </Base.Root>
  );
}
