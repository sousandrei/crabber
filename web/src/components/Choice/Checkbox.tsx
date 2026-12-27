import { Checkbox as Base } from "@base-ui/react/checkbox";
import { Check, Minus } from "lucide-react";
import styles from "./Choice.module.css";

type CheckboxProps = Pick<
  Base.Root.Props,
  "checked" | "onCheckedChange" | "indeterminate" | "disabled" | "name" | "value"
> & { label: string; hideLabel?: boolean };

export function Checkbox({ label, hideLabel, indeterminate, ...props }: CheckboxProps) {
  const Mark = indeterminate ? Minus : Check;
  return (
    <Base.Root
      aria-label={hideLabel ? label : undefined}
      {...props}
      indeterminate={indeterminate}
      className={styles.row}
    >
      <span className={styles.control}>
        <Base.Indicator className={styles.mark}>
          <Mark size={16} strokeWidth={3} aria-hidden />
        </Base.Indicator>
      </span>
      {!hideLabel && <span>{label}</span>}
    </Base.Root>
  );
}
