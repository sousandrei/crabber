import { CheckCircle2, X } from "lucide-react";
import { Button } from "../../components/Button/Button";
import { IconButton } from "../../components/IconButton/IconButton";
import { useFileSizes } from "../capacity/queries";
import { footprint, sizeLabel } from "../capacity/sizes";
import { ReleaseHistory } from "./ReleaseHistory";
import styles from "./ReleaseHistory.module.css";
import type { RecentDownload } from "./recent";
import { recentHours } from "./recent";
import { episodes } from "./rows";

type Props = {
  entries: RecentDownload[];
  dismiss: (items: RecentDownload[]) => void;
};

export function RecentActivity({ entries, dismiss }: Props) {
  const files = useFileSizes(entries.flatMap((entry) => entry.units.map((unit) => unit.mediaId)));
  if (!entries.length) return null;
  return (
    <section className={styles.completed} aria-label="Recent activity">
      <header className={styles.heading}>
        <h2>
          Recent activity <span>Last {recentHours} hours</span>
        </h2>
        <Button variant="ghost" onClick={() => dismiss(entries)}>
          Clear all
        </Button>
      </header>
      {entries.map((entry) => {
        const title = [entry.title.displayTitle, episodes(entry.units)].filter(Boolean).join(" · ");
        const date = new Date(entry.completed);
        const ids = entry.units.map((unit) => unit.mediaId);
        const job = entry.job;
        const transfers = new Map(job ? ids.map((id) => [id, job] as const) : []);
        const size = sizeLabel(footprint(ids, files, transfers));
        return (
          <article key={entry.key} className={styles.recent}>
            <CheckCircle2 size={20} aria-hidden />
            <div>
              <a href={`/title/${entry.title.id}`}>{title}</a>
              <div className={styles.details}>
                <span>Ready in Jellyfin</span>
                <time dateTime={date.toISOString()} title={date.toLocaleString()}>
                  {date.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}
                </time>
                {entry.client && <span>{entry.client}</span>}
                {size && <span>{size}</span>}
              </div>
              {entry.attempts.map((group) => (
                <ReleaseHistory key={group.history.acquisitionId} {...group} completed />
              ))}
            </div>
            <IconButton
              icon={X}
              label={`Dismiss ${title} from recent activity`}
              onClick={() => dismiss([entry])}
            />
          </article>
        );
      })}
    </section>
  );
}
