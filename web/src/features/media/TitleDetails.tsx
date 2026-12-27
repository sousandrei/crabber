import { Star } from "lucide-react";
import { type ReactNode, useId } from "react";
import { Artwork } from "../../components/Artwork/Artwork";
import styles from "./TitleDetails.module.css";

type TitleDetailsProps = {
  title: string;
  src?: string;
  year?: number;
  runtime?: string;
  rating?: number;
  synopsis?: string;
  actions: ReactNode;
  heading?: "h1" | "h2";
};

export function TitleDetails({
  title,
  src,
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
        {src && (
          <div className={styles.art}>
            <Artwork src={src} alt="" />
          </div>
        )}
        <div className={styles.identity}>
          <Heading className={styles.title} id={id}>
            {title}
          </Heading>
          <div className={styles.facts}>
            {year != null && <span>{year}</span>}
            {runtime && <span>{runtime}</span>}
            {rating != null && (
              <span>
                <Star aria-hidden size={15} fill="currentColor" />
                {rating.toLocaleString(undefined, { maximumFractionDigits: 1 })}/10
              </span>
            )}
          </div>
        </div>
        {synopsis && <p className={styles.synopsis}>{synopsis}</p>}
        <div className={styles.actions}>{actions}</div>
      </div>
    </section>
  );
}
