import { CalendarCheck, Download, Package } from "lucide-react";
import { Button } from "../../../components/Button/Button";
import { Accordion } from "../../../components/Expansion/Accordion";
import { AlertDialog } from "../../../components/Overlay/AlertDialog";
import { EpisodeRow } from "./EpisodeRow";
import styles from "./SeasonList.module.css";

export type Episode = {
  id: string;
  number: number;
  title: string;
  duration: string;
  state: "available" | "searching" | "waiting" | "ready" | "external" | "downloading";
  progress?: number;
};
export type Season = {
  id: string;
  number: number;
  episodes: readonly Episode[];
  future: boolean;
  ongoing?: boolean;
  pack?: { id: string; affected: readonly string[] };
};
export type EpisodeActions = {
  onWatch: (episode: Episode) => void;
  onDownload: (id: string) => void;
  onCancel: (id: string) => void;
  onDelete: (id: string) => void;
};
type SeasonListProps = EpisodeActions & {
  seasons: readonly Season[];
  onStopFuture: (id: string) => void;
};

function SeasonContent({
  season,
  actions,
  onStopFuture,
}: {
  season: Season;
  actions: EpisodeActions;
  onStopFuture: SeasonListProps["onStopFuture"];
}) {
  const { pack, episodes } = season;
  return (
    <>
      <div className={styles.tools}>
        {pack ? (
          <>
            <span className={styles.pack}>
              <Package size={17} aria-hidden />
              One download
            </span>
            <AlertDialog
              title="Delete the entire pack?"
              description="These episodes share one download. Deleting it removes all of them from the shared library."
              trigger={<Button variant="ghost">Delete pack</Button>}
              confirmLabel="Delete pack"
              onConfirm={() => actions.onDelete(pack.id)}
            >
              <ul className={styles.affected}>
                {pack.affected.map((name) => (
                  <li key={name}>{name}</li>
                ))}
              </ul>
            </AlertDialog>
          </>
        ) : null}
        {season.future ? (
          <>
            <span className={styles.pack}>
              <CalendarCheck size={17} aria-hidden />
              New episodes selected
            </span>
            <AlertDialog
              title="Stop future episodes?"
              description="Existing downloads and episodes already selected will stay as they are."
              trigger={
                <Button variant="secondary" aria-label="Stop future episodes">
                  Stop
                </Button>
              }
              confirmLabel="Stop future episodes"
              onConfirm={() => onStopFuture(season.id)}
            >
              Season {season.number}
            </AlertDialog>
          </>
        ) : (
          !pack &&
          (season.ongoing || episodes.some((item) => item.state === "available")) && (
            <Button variant="secondary" onClick={() => actions.onDownload(season.id)}>
              <Download aria-hidden /> Download season
            </Button>
          )
        )}{" "}
      </div>
      <ol className={styles.episodes}>
        {episodes.map((episode) => (
          <EpisodeRow
            key={episode.id}
            episode={episode}
            season={season.number}
            packed={Boolean(pack)}
            actions={actions}
          />
        ))}
      </ol>
    </>
  );
}

export function SeasonList({ seasons, onStopFuture, ...actions }: SeasonListProps) {
  const first = seasons[0];
  if (!first) return null;
  return (
    <div className={styles.seasons}>
      <Accordion
        defaultValue={[first.id]}
        items={seasons.map((season) => ({
          value: season.id,
          label: (
            <span className={styles.summary}>
              <span>Season {season.number}</span>
              <small>
                {season.episodes.length} {season.episodes.length === 1 ? "episode" : "episodes"}
                {season.pack ? " · Pack" : ""}
              </small>
            </span>
          ),
          content: <SeasonContent season={season} actions={actions} onStopFuture={onStopFuture} />,
        }))}
      />
    </div>
  );
}
