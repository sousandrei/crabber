import { Artwork, type ArtworkProps } from "../../components/Artwork/Artwork";
import styles from "./MediaCard.module.css";

type MediaCardProps = Pick<ArtworkProps, "format" | "src"> & {
  title: string;
  year?: number;
  href: string;
};

export function MediaCard({ title, year, href, src, format }: MediaCardProps) {
  return (
    <a className={styles.card} href={href}>
      <Artwork src={src} alt="" format={format} />
      <span className={styles.caption}>
        <span>{title}</span>
        {year != null && <small>{year}</small>}
      </span>
    </a>
  );
}
