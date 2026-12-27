import type { ActivityUnit, ReplacementHistory } from "../../api/generated/crabber/v1/selection_pb";
import { Disclosure } from "../../components/Expansion/Disclosure";
import { bytes } from "../capacity/sizes";
import styles from "./ReleaseHistory.module.css";
import { episodes } from "./rows";

function explanation(reason?: string) {
  switch (reason) {
    case "Missing Usenet articles":
      return "Some parts of this download were missing on the Usenet server.";
    case "Insufficient repair data":
      return "Too many parts were missing or damaged for SABnzbd to repair this copy.";
    case "Torrent stalled":
      return "The torrent stopped making progress.";
    case "Quality upgrade":
      return "Crabber found a copy closer to your preferred quality.";
    case "Incomplete release":
      return "SABnzbd couldn’t download the complete file.";
    default:
      return reason ?? "Crabber tried another copy. The reason wasn’t saved.";
  }
}

export function ReleaseHistory({
  history,
  units,
  completed = false,
}: {
  history: ReplacementHistory;
  units: ActivityUnit[];
  completed?: boolean;
}) {
  const { releases } = history;
  const unit = units[0];
  if (!unit || !releases.length) return null;

  const count = releases.length;
  const previous =
    count === 1 ? "Why Crabber tried another copy" : `Why Crabber tried ${count} other copies`;
  const status = completed
    ? undefined
    : unit.submitted
      ? "Trying another copy"
      : "Looking for another copy";
  const label = [
    completed && unit.title?.displayTitle,
    completed && episodes(units),
    status,
    completed ? previous : `${count} earlier ${count === 1 ? "copy" : "copies"}`,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className={styles.history}>
      <Disclosure label={label}>
        <ol className={styles.attempts} reversed>
          {[...releases].reverse().map((release) => (
            <li key={`${release.client}:${release.title}:${release.sizeBytes}`}>
              <strong>{explanation(release.reason)}</strong>
              <span>
                {release.client}
                {release.sizeBytes ? ` · ${bytes(release.sizeBytes)}` : ""}
              </span>
              {release.title && <p>{release.title}</p>}
            </li>
          ))}
        </ol>
      </Disclosure>
    </div>
  );
}
