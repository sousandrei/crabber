import type { ReactNode } from "react";
import { Artwork, type ArtworkProps } from "../../components/Artwork/Artwork";
import styles from "./MediaCard.module.css";
import { MediaFacts, type MediaFactsProps } from "./MediaFacts";

type MediaCardProps = Pick<ArtworkProps, "format" | "src"> &
  MediaFactsProps & {
    title: string;
    href?: string;
    artwork?: ReactNode;
  };

export function MediaCard({
  title,
  mediaType,
  year,
  runtime,
  rating,
  href,
  src,
  format,
  artwork,
}: MediaCardProps) {
  const Wrapper = href ? "a" : "div";
  return (
    <Wrapper className={styles.card} href={href}>
      {artwork ?? <Artwork src={src} alt="" format={format} />}
      <span className={styles.caption}>{title}</span>
      <MediaFacts mediaType={mediaType} compact year={year} runtime={runtime} rating={rating} />
    </Wrapper>
  );
}
