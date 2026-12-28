import { Star } from "lucide-react";
import { type Title, TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import styles from "./MediaFacts.module.css";

export type MediaFactsProps = {
  mediaType?: string;
  year?: number;
  runtime?: string;
  rating?: number;
};

export function MediaFacts({
  mediaType,
  year,
  runtime,
  rating,
  compact = false,
}: MediaFactsProps & { compact?: boolean }) {
  if (!mediaType && year == null && !runtime && rating == null) return null;

  return (
    <span className={styles.facts} data-compact={compact}>
      {mediaType && <span>{mediaType}</span>}
      {year != null && <span>{year}</span>}
      {runtime && <span className={mediaType ? styles.extraRuntime : undefined}>{runtime}</span>}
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

export function kindLabel({ kind, anime }: Title) {
  if (kind === TitleKind.SCENE) return "Scene";
  if (kind === TitleKind.SERIES) return anime ? "Anime series" : "Series";
  if (kind === TitleKind.MOVIE) return anime ? "Anime movie" : "Movie";
  if (kind === TitleKind.SPECIAL) return anime ? "Anime special" : "Special";
  return anime ? "Anime" : undefined;
}

export function facts(title: Title) {
  const minutes = Math.round((title.runtimeSeconds ?? 0) / 60);
  return {
    title: title.displayTitle,
    mediaType: title.adult ? kindLabel(title) : undefined,
    year: title.year,
    rating: title.rating,
    runtime: minutes
      ? new Intl.NumberFormat(undefined, { style: "unit", unit: "minute" }).format(minutes)
      : undefined,
  };
}
