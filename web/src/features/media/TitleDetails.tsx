import { Button } from "@base-ui/react/button";
import { type ReactNode, useId, useLayoutEffect, useRef, useState } from "react";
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

function Synopsis({ text }: { text: string }) {
  const id = useId();
  const paragraph = useRef<HTMLParagraphElement>(null);
  const [expanded, setExpanded] = useState(false);
  const [clipped, setClipped] = useState(false);

  useLayoutEffect(() => {
    const node = paragraph.current;
    if (!node || expanded) return;
    const measure = () => setClipped(node.scrollHeight > node.clientHeight + 1);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(node);
    return () => resize.disconnect();
  }, [expanded]);

  return (
    <div className={styles.synopsis}>
      <p ref={paragraph} id={id} data-expanded={expanded}>
        {text}
      </p>
      {clipped && (
        <Button
          className={styles.more}
          aria-expanded={expanded}
          aria-controls={id}
          onClick={() => setExpanded(!expanded)}
        >
          {expanded ? "Show less" : "Read more"}
        </Button>
      )}
    </div>
  );
}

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
        {synopsis && <Synopsis key={synopsis} text={synopsis} />}
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
    </section>
  );
}
