import { ArrowDownToLine, CheckCircle2, CircleAlert, Clock3 } from "lucide-react";
import { TitleKind } from "../../api/generated/crabber/v1/discovery_pb";
import type { Download } from "../../api/generated/crabber/v1/download_pb";
import type { LibraryEntry } from "../../api/generated/crabber/v1/selection_pb";
import { finished, transferStatus } from "../activity/status";
import { footprint, type Sizes, sizeLabel } from "../capacity/sizes";
import { MediaCard } from "./MediaCard";
import styles from "./MyMedia.module.css";
import { poster } from "./PosterGrid";

type Props = { files: Sizes; entry: LibraryEntry; transfers: ReadonlyMap<string, Download> };

function status({ entry, transfers }: Omit<Props, "files">) {
  // A pack appears under every episode it owns. Count its progress once.
  const units = entry.mediaIds.map((id) => transfers.get(id));
  const jobs = new Set(units.filter((job) => job !== undefined));
  const states = [...jobs].flatMap(({ progress }) =>
    finished(progress) ? [] : [transferStatus(progress, false)],
  );
  if (states.some((s) => s.state === "attention"))
    return { icon: CircleAlert, text: "Needs attention", tone: "warning" };
  if (states.some((s) => s.state === "stalled"))
    return { icon: CircleAlert, text: "Waiting for a source", tone: "warning" };

  const active = states.filter((s) => s.state === "downloading");
  if (active.length) {
    return {
      icon: ArrowDownToLine,
      text:
        active.length === 1 && active[0]
          ? `Downloading · ${active[0].percent}%`
          : `${active.length} transfers`,
      tone: "active",
    };
  }
  const processing = states.find((s) => s.state === "processing");
  if (processing && "message" in processing) return { icon: Clock3, text: processing.message };

  const total = entry.mediaIds.length;
  if (entry.inJellyfin)
    return {
      icon: CheckCircle2,
      text:
        entry.inJellyfin === total ? "In Jellyfin" : `${entry.inJellyfin} of ${total} in Jellyfin`,
      tone: "available",
    };
  const complete = units.filter((job) => finished(job?.progress)).length;
  if (complete)
    return {
      icon: CheckCircle2,
      text: complete === total ? "Transfer complete" : `${complete} of ${total} downloaded`,
    };
  if (states.length)
    return {
      icon: Clock3,
      text: states.length === 1 && states[0]?.state === "waiting" ? states[0].message : "Waiting",
    };
  if (!total && entry.following) return { icon: Clock3, text: "Following series" };
  return { icon: Clock3, text: "Requested" };
}

export function LibraryCard({ entry, transfers, files }: Props) {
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
  const size = sizeLabel(footprint(entry.mediaIds, files, transfers));
  const { icon: Icon, text, tone } = status({ entry, transfers });
  return (
    <li>
      <MediaCard {...poster(title)} mediaType={type} runtime={undefined} />
      <span className={styles.state} data-tone={tone}>
        <Icon aria-hidden size={15} />
        {[text, size].filter(Boolean).join(" · ")}
      </span>
    </li>
  );
}
