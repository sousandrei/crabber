import { Checkbox as Base } from "@base-ui/react/checkbox";
import { Check, Minus } from "lucide-react";
import styles from "./Choice.module.css";

type CheckboxProps = Pick<
  Base.Root.Props,
  "checked" | "onCheckedChange" | "indeterminate" | "disabled" | "name" | "value"
> & { label: string };

export function Checkbox({ label, indeterminate, ...props }: CheckboxProps) {
  const Mark = indeterminate ? Minus : Check;
  return (
    <Base.Root {...props} indeterminate={indeterminate} className={styles.row}>
      <span className={styles.control}>
        <Base.Indicator className={styles.mark}>
          <Mark size={16} strokeWidth={3} aria-hidden />
        </Base.Indicator>
      </span>
      <span>{label}</span>
    </Base.Root>
  );
}
