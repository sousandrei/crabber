import { Artwork, type ArtworkProps } from "../../components/Artwork/Artwork";
import styles from "./MediaCard.module.css";
import { MediaFacts, type MediaFactsProps } from "./MediaFacts";

type MediaCardProps = Pick<ArtworkProps, "format" | "src"> &
  MediaFactsProps & {
    title: string;
    href: string;
  };

export function MediaCard({ title, year, runtime, rating, href, src, format }: MediaCardProps) {
  return (
    <a className={styles.card} href={href}>
      <Artwork src={src} alt="" format={format} />
      <span className={styles.caption}>{title}</span>
      <MediaFacts compact year={year} runtime={runtime} rating={rating} />
    </a>
  );
}
