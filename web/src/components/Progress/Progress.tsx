import { Progress as Base } from "@base-ui/react/progress";
import styles from "./Progress.module.css";

type ProgressProps = { label: string; value: number | null };

export function Progress({ label, value }: ProgressProps) {
  return (
    <Base.Root aria-label={label} value={value}>
      <Base.Track className={styles.track}>
        <Base.Indicator className={styles.indicator} />
      </Base.Track>
    </Base.Root>
  );
}
