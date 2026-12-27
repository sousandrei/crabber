import { ArrowDownToLine, CheckCircle2, CircleAlert, Clock3 } from "lucide-react";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import type { Download } from "../../api/generated/crabber/v1/download_pb";
import type { LibraryEntry } from "../../api/generated/crabber/v1/selection_pb";
import { MediaCard } from "./MediaCard";
import styles from "./MyMedia.module.css";
import { poster } from "./PosterGrid";

type Props = { entry: LibraryEntry; transfers: ReadonlyMap<string, Download> };

function status({ entry, transfers }: Props) {
  // A pack appears under every episode it owns. Count its progress once.
  const units = entry.mediaIds.map((id) => transfers.get(id));
  const jobs = new Set(units.filter((job) => job !== undefined));
  const progress = [...jobs].map((job) => job.progress);
  if (progress.some((p) => p?.needsReplacement || p?.state.toLowerCase().includes("stalled")))
    return { icon: CircleAlert, text: "Waiting for a source", tone: "warning" };

  const active = progress.filter((p) => p && p.fraction < 1);
  if (active.length) {
    const percent =
      active.length === 1 && active[0] ? Math.floor(active[0].fraction * 100) : undefined;
    return {
      icon: ArrowDownToLine,
      text:
        percent === undefined
          ? `${active.length} transfers`
          : `${active[0]?.state.toLowerCase().includes("paused") ? "Paused" : "Downloading"} · ${percent}%`,
      tone: "active",
    };
  }

  const total = entry.mediaIds.length;
  if (entry.inJellyfin)
    return {
      icon: CheckCircle2,
      text:
        entry.inJellyfin === total ? "In Jellyfin" : `${entry.inJellyfin} of ${total} in Jellyfin`,
      tone: "available",
    };
  const complete = units.filter((job) => job?.progress?.fraction === 1).length;
  if (complete)
    return {
      icon: CheckCircle2,
      text: complete === total ? "Transfer complete" : `${complete} of ${total} downloaded`,
    };
  if (jobs.size) return { icon: Clock3, text: "Waiting for updates" };
  if (!total && entry.following) return { icon: Clock3, text: "Following series" };
  return { icon: Clock3, text: "Requested" };
}

export function LibraryCard({ entry, transfers }: Props) {
  const title = entry.title;
  if (!title) return null;
  const count = entry.mediaIds.length;
  const type =
    title.kind === TitleKind.SERIES
      ? count
        ? `${count.toLocaleString()} ${count === 1 ? "episode" : "episodes"}`
        : "Series"
      : title.kind === TitleKind.MOVIE
        ? "Movie"
        : undefined;
  const { icon: Icon, text, tone } = status({ entry, transfers });
  return (
    <li>
      <MediaCard {...poster(title)} mediaType={type} runtime={undefined} />
      <span className={styles.state} data-tone={tone}>
        <Icon aria-hidden size={15} />
        {text}
      </span>
    </li>
  );
}
