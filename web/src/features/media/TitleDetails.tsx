import { type ReactNode, useId } from "react";
import { Artwork } from "../../components/Artwork/Artwork";
import { Skeleton } from "../../components/Skeleton/Skeleton";
import { MediaFacts, type MediaFactsProps } from "./MediaFacts";
import styles from "./TitleDetails.module.css";

type TitleDetailsProps = MediaFactsProps & {
  title: string;
  src?: string;
  loadingArtwork?: boolean;
  synopsis?: string;
  actions: ReactNode;
  heading?: "h1" | "h2";
};

export function TitleDetails({
  title,
  src,
  loadingArtwork,
  year,
  runtime,
  rating,
  synopsis,
  actions,
  heading: Heading = "h1",
}: TitleDetailsProps) {
  const id = useId();
  return (
    <section aria-labelledby={id} className={styles.details}>
      <div className={styles.layout}>
        {(src || loadingArtwork) && (
          <div className={styles.art}>
            {src ? <Artwork src={src} alt="" /> : <Skeleton height="100%" borderRadius={20} />}
          </div>
        )}
        <div className={styles.identity}>
          <Heading className={styles.title} id={id}>
            {title}
          </Heading>
          <MediaFacts year={year} runtime={runtime} rating={rating} />
        </div>
        {synopsis && <p className={styles.synopsis}>{synopsis}</p>}
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
    </section>
  );
}
