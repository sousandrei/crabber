import { type Dispatch, type SetStateAction, useState } from "react";
import { Button } from "../../../components/Button/Button";
import { FreeSpace } from "../../capacity/Capacity";
import { useTitleRequests } from "../options/Requests";
import { type Picks, remaining, summary, targets } from "./picks";
import { Removal } from "./Removal";
import styles from "./SeasonList.module.css";
import { dropped, type RemovalJob } from "./selection";

type Props = {
  id: string;
  missing?: string[];
  picks: Picks;
  setPicks: Dispatch<SetStateAction<Picks>>;
  removals: RemovalJob[];
  setRemovals: Dispatch<SetStateAction<RemovalJob[]>>;
};

export function DraftBar({ id, missing, picks, setPicks, removals, setRemovals }: Props) {
  const { busy, ready, error, change, setChoosing } = useTitleRequests();
  const [reviewing, setReviewing] = useState(false);
  const ids = targets(picks);
  const count = removals.reduce((sum, job) => sum + dropped(job).length, 0);
  const retained = removals.flatMap((job) => job.retained ?? []);
  const shared = removals.some((job) => job.affectedMediaIds.length > 1);
  const status = [
    missing
      ? `${missing.length} missing episode${missing.length === 1 ? "" : "s"} to download`
      : ids.length && `${summary(picks, id)} to download`,
    retained.length && `${retained.length} to download again`,
    count && `${count} episode${count === 1 ? "" : "s"} to remove`,
  ]
    .filter(Boolean)
    .join(" · ");

  function apply() {
    change(
      {
        kind: "batch",
        ids,
        items: removals,
        onAccepted: (target) => setPicks((current) => remaining(current, target)),
        onRemoved: (job) => setRemovals((current) => current.filter((item) => item !== job)),
      },
      { onSuccess: () => setChoosing(false) },
    );
  }

  return (
    <>
      <div className={styles.confirm}>
        <div role="status" className={styles.changes}>
          <span>{busy ? "Updating episodes…" : status || "No changes"}</span>
          {!busy && status && <FreeSpace />}
          {!busy && missing && (
            <small>Existing episodes stay available until a replacement pack is verified.</small>
          )}
          {!busy && retained.length > 0 && (
            <small>
              Crabber will delete the whole pack, then download only the episodes you selected.
            </small>
          )}
          {!busy && !retained.length && shared && (
            <small>Episodes in the same pack or request are removed together.</small>
          )}
        </div>
        <div className={styles.actions}>
          <Button variant="ghost" disabled={busy} onClick={() => setChoosing(false)}>
            Cancel
          </Button>
          <Button
            disabled={!ready || !status}
            pending={busy}
            onClick={() => (count ? setReviewing(true) : apply())}
          >
            {count ? "Review removals" : "Download selection"}
          </Button>
        </div>
        {error && (
          <span role="alert">
            Couldn’t apply all changes. Review the remaining changes before trying again.
          </span>
        )}
      </div>
      {reviewing && (
        <Removal
          id={id}
          name="Whole series"
          items={removals}
          additions={missing ?? ids}
          onConfirm={apply}
          onDismiss={() => setReviewing(false)}
        />
      )}
    </>
  );
}
