import { ArrowDown, CircleAlert, CirclePause, Clock3, PackageOpen, Unplug, X } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Artwork } from "../../components/Artwork/Artwork";
import { Badge } from "../../components/Badge/Badge";
import { IconButton } from "../../components/IconButton/IconButton";
import { AlertDialog } from "../../components/Overlay/AlertDialog";
import { Progress } from "../../components/Progress/Progress";
import styles from "./DownloadItem.module.css";

const states = {
  waiting: { label: "Waiting", icon: Clock3, tone: "neutral" },
  attention: { label: "Needs attention", icon: CircleAlert, tone: "danger" },
  downloading: { label: "Downloading", icon: ArrowDown, tone: "accent" },
  stalled: { label: "Stalled", icon: CirclePause, tone: "warning" },
  processing: { label: "Finishing up", icon: PackageOpen, tone: "neutral" },
  unavailable: { label: "Client offline", icon: Unplug, tone: "danger" },
} as const;

export type DownloadItemProps = {
  title: string;
  subtitle?: string;
  total?: string;
  titleId?: string;
  src?: string;
  artwork?: ReactNode;
  history?: ReactNode;
  recovery?: ReactNode;
  action?: ReactNode;
  episodes?: readonly string[];
  onRemove?: () => void;
} & TransferState;

export type TransferState =
  | { state: "downloading"; percent: number; size?: string; speed?: string; eta?: string }
  | {
      state: "stalled";
      percent: number;
      size?: string;
      message: string;
      alternativeAt?: bigint;
      recovering?: boolean;
    }
  | { state: "processing"; message: string; stage?: string }
  | { state: "unavailable" | "waiting" | "attention"; message: string };

function AlternativeSearch({ at }: { at: bigint }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30000);
    return () => clearInterval(timer);
  }, []);
  const minutes = Math.ceil((Number(at) * 1000 - now) / 60000);
  if (minutes <= 0) return <span>Checking for alternatives…</span>;
  const delay = [
    minutes >= 60 && `${Math.floor(minutes / 60)} hr`,
    minutes % 60 && `${minutes % 60} min`,
  ]
    .filter(Boolean)
    .join(" ");
  return <span>Checking for alternatives in {delay}</span>;
}

function Transfer({ item }: { item: DownloadItemProps }) {
  return (
    <div className={styles.transfer}>
      {"percent" in item && <Progress value={item.percent} label={`${item.title} download`} />}
      <div className={styles.stats}>
        {"percent" in item && (
          <span>
            <strong>{item.percent}%</strong> {item.size}
          </span>
        )}
        {item.state === "downloading" ? (
          <span>{[item.speed, item.eta].filter(Boolean).join(" · ")}</span>
        ) : (
          <span>
            {[item.message, !("percent" in item) && item.total].filter(Boolean).join(" · ")}
          </span>
        )}
      </div>
      {item.state === "stalled" && item.alternativeAt !== undefined && (
        <AlternativeSearch at={item.alternativeAt} />
      )}
      {item.state === "stalled" && item.recovering && item.alternativeAt === undefined && (
        <span>Looking for another copy</span>
      )}
      {item.recovery}
      {item.history}
    </div>
  );
}

export function DownloadItem(item: DownloadItemProps) {
  const { title, src, episodes, onRemove } = item;
  const status = states[item.state];
  return (
    <article className={styles.row} aria-label={[title, item.subtitle].filter(Boolean).join(" · ")}>
      <div className={styles.image}>{item.artwork ?? <Artwork src={src} alt="" />}</div>
      <div className={styles.identity}>
        {item.titleId ? (
          <a className={styles.link} href={`/title/${item.titleId}`}>
            {title}
          </a>
        ) : (
          <strong>{title}</strong>
        )}
        {item.subtitle && <span>{item.subtitle}</span>}
      </div>
      <div className={styles.action}>
        <Badge tone={status.tone} icon={status.icon}>
          {item.state === "processing" ? (item.stage ?? status.label) : status.label}
        </Badge>
        {item.action && <div className={styles.controls}>{item.action}</div>}
        {onRemove && (
          <AlertDialog
            title="Remove download?"
            description="This stops the download and removes its files for everyone."
            confirmLabel="Stop and remove"
            onConfirm={onRemove}
            trigger={<IconButton label={`Remove download of ${title}`} icon={X} />}
          >
            <strong>{title}</strong>
            {episodes?.length ? (
              <ul className={styles.episodes}>
                {episodes.map((episode) => (
                  <li key={episode}>{episode}</li>
                ))}
              </ul>
            ) : null}
          </AlertDialog>
        )}
      </div>
      <Transfer item={item} />
    </article>
  );
}
