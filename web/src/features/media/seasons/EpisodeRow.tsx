import { Download, Play, Trash2, X } from "lucide-react";
import { IconButton } from "../../../components/IconButton/IconButton";
import { AlertDialog } from "../../../components/Overlay/AlertDialog";
import { Progress } from "../../../components/Progress/Progress";
import type { Episode, EpisodeActions } from "./SeasonList";
import styles from "./SeasonList.module.css";

type EpisodeProps = { episode: Episode; season: number; packed: boolean; actions: EpisodeActions };

function EpisodeControls({ episode, season, packed, actions }: EpisodeProps) {
  const { id, title, state } = episode;
  const name = `S${season} E${episode.number} · ${title}`;

  if (state === "available")
    return (
      <IconButton
        icon={Download}
        label={`Download ${name}`}
        onClick={() => actions.onDownload(id)}
      />
    );
  if (state === "searching" || state === "waiting")
    return (
      <IconButton
        icon={X}
        label={`Cancel request for ${name}`}
        onClick={() => actions.onCancel(id)}
      />
    );
  return (
    <>
      {state !== "downloading" && (
        <span className={styles.watch}>
          <IconButton
            icon={Play}
            label={`Watch ${name}`}
            onClick={() => actions.onWatch(episode)}
          />
        </span>
      )}
      {!packed && state !== "external" && (
        <AlertDialog
          title="Delete this episode?"
          description="This removes the episode and its files for everyone. Other episodes are unaffected."
          trigger={<IconButton icon={Trash2} label={`Delete ${name}`} />}
          confirmLabel="Delete episode"
          onConfirm={() => actions.onDelete(id)}
        >
          {name}
        </AlertDialog>
      )}
    </>
  );
}

const labels = {
  available: "",
  searching: "Searching",
  waiting: "Waiting for release",
  external: "In Jellyfin",
  ready: "Ready to watch",
  downloading: "Downloading",
};
export function EpisodeRow(props: EpisodeProps) {
  const { episode } = props;
  const { number, title, duration, state, progress } = episode;
  return (
    <li className={styles.row}>
      <span className={styles.number}>{String(number).padStart(2, "0")}</span>
      <div className={styles.info}>
        <strong>{title}</strong>
        <div className={styles.detail}>
          {duration}
          {labels[state] && ` · ${labels[state]}`}
          {state === "downloading" && progress != null && ` ${progress}%`}
        </div>
        {state === "downloading" && (
          <div className={styles.progress}>
            <Progress label={`Downloading ${title}`} value={progress ?? null} />
          </div>
        )}
      </div>
      <div className={styles.controls}>
        <EpisodeControls {...props} />
      </div>
    </li>
  );
}
