import { ArrowRight } from "lucide-react";
import {
  HomepageFeed,
  type HomepageRow,
  type Title,
} from "../../api/generated/crabber/v1/discovery_pb";
import { facts } from "./Catalog";
import { useImage } from "./CatalogArtwork";
import { MediaFacts } from "./MediaFacts";
import styles from "./Spotlight.module.css";

function featured(rows: HomepageRow[]) {
  const candidates = new Map<string, Title>();
  for (const row of rows) {
    if (row.feed !== HomepageFeed.TRENDING_MOVIES && row.feed !== HomepageFeed.TRENDING_SERIES)
      continue;
    for (const title of row.titles) {
      if (title.id && title.hasBackground) candidates.set(title.id, title);
    }
  }

  if (!candidates.size) return [];
  const titles = [...candidates.values()];
  const start = Math.floor(Date.now() / 86400000) % titles.length;
  return titles.slice(start).concat(titles.slice(0, start)).slice(0, 3);
}

function Still({ title }: { title: Title }) {
  const { url } = useImage(title);
  return (
    <a className={styles.still} href={`/title/${title.id}`}>
      {url && <img src={url} alt="" />}
      <span>{title.displayTitle}</span>
    </a>
  );
}

export function Spotlight({ rows }: { rows: HomepageRow[] }) {
  const [lead, ...others] = featured(rows);
  const { url, loading } = useImage(lead);
  if (!lead || (!loading && !url)) return null;

  const split =
    import.meta.env.DEV &&
    others.length === 2 &&
    new URLSearchParams(location.search).get("layout") === "split";
  return (
    <section className={styles.feature} data-split={split} aria-label="Featured today">
      <div className={styles.lead}>
        {url && <img className={styles.backdrop} src={url} alt="" fetchPriority="high" />}
        <div className={styles.copy}>
          <span className={styles.kicker}>Featured today</span>
          <h2>{lead.displayTitle}</h2>
          <MediaFacts {...facts(lead)} />
          {lead.synopsis && <p>{lead.synopsis}</p>}
          <a
            className={styles.action}
            href={`/title/${lead.id}`}
            aria-label={`View details for ${lead.displayTitle}`}
          >
            View details <ArrowRight size={18} aria-hidden />
          </a>
        </div>
      </div>
      {split && (
        <div className={styles.pair}>
          {others.map((title) => (
            <Still key={title.id} title={title} />
          ))}
        </div>
      )}
    </section>
  );
}
