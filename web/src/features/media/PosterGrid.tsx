import type { Title } from "../../api/generated/crabber/v1/discovery_pb";
import { Skeleton } from "../../components/Skeleton/Skeleton";
import { CatalogArtwork } from "./CatalogArtwork";
import { MediaCard } from "./MediaCard";
import { facts, kindLabel } from "./MediaFacts";
import styles from "./PosterGrid.module.css";

export function poster(title: Title) {
  return {
    ...facts(title),
    href: title.id ? `/title/${title.id}` : undefined,
    artwork: <CatalogArtwork title={title} poster />,
  };
}

export function PosterGrid({ titles, showKind = false }: { titles: Title[]; showKind?: boolean }) {
  return (
    <ul className={styles.grid}>
      {titles.map((title) => (
        <li key={title.id}>
          <MediaCard
            {...poster(title)}
            mediaType={showKind || title.adult ? kindLabel(title) : undefined}
          />
        </li>
      ))}
    </ul>
  );
}

export function PendingPosters() {
  return (
    <div className={styles.grid} aria-hidden="true">
      {[1, 2, 3, 4, 5, 6].map((slot) => (
        <div key={slot} className={styles.placeholder}>
          <div>
            <Skeleton height="100%" borderRadius={20} />
          </div>
          <Skeleton width="76%" />
          <Skeleton width="55%" height="0.8rem" />
        </div>
      ))}
    </div>
  );
}
