import type { ActivityUnit, ReplacementHistory } from "../../api/generated/crabber/v1/selection_pb";
import { Disclosure } from "../../components/Expansion/Disclosure";
import { bytes } from "../capacity/sizes";
import styles from "./ReleaseHistory.module.css";
import { episodes } from "./rows";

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
  const previous = `${count} previous ${count === 1 ? "release" : "releases"}`;
  const status = completed
    ? "Completed"
    : unit.submitted
      ? `Attempt ${count + 1}`
      : "Finding a replacement";
  const label = [
    completed && unit.title?.displayTitle,
    completed && episodes(units),
    status,
    previous,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className={styles.history}>
      <Disclosure label={label}>
        <ol className={styles.attempts} reversed>
          {[...releases].reverse().map((release) => (
            <li key={`${release.client}:${release.title}:${release.sizeBytes}`}>
              <strong>{release.reason ?? "Reason not recorded"}</strong>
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
