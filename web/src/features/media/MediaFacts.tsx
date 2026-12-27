import { Star } from "lucide-react";
import styles from "./MediaFacts.module.css";

export type MediaFactsProps = {
  year?: number;
  runtime?: string;
  rating?: number;
};

export function MediaFacts({
  year,
  runtime,
  rating,
  compact = false,
}: MediaFactsProps & { compact?: boolean }) {
  if (year == null && !runtime && rating == null) return null;

  return (
    <span className={styles.facts} data-compact={compact}>
      {year != null && <span>{year}</span>}
      {runtime && <span>{runtime}</span>}
      {rating != null && (
        <span className={styles.rating}>
          <Star aria-hidden size={compact ? 13 : 15} fill="currentColor" />
          <span>
            {rating.toLocaleString(undefined, { maximumFractionDigits: 1 })}
            <span className={styles.scale}>/10</span>
          </span>
        </span>
      )}
    </span>
  );
}
