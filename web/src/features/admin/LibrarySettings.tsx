import { Eye, History, LockKeyhole } from "lucide-react";
import {
  type GetSetupResponse,
  RetentionPolicy as Policy,
} from "../../api/generated/crabber/v1/setup_pb";
import { Switch } from "../../components/Choice/Switch";
import { Select } from "../../components/Select/Select";
import styles from "./Administration.module.css";
import { SectionHeading } from "./FieldHelp";

export const policies = [
  {
    value: "keep",
    label: "Keep everything",
    policy: Policy.KEEP_EVERYTHING,
    description: "No automatic removal.",
  },
  {
    value: "balanced",
    label: "Balanced",
    policy: Policy.BALANCED,
    description: "7 days after watching, 90 days if unwatched.",
  },
  {
    value: "space",
    label: "Save space",
    policy: Policy.SAVE_SPACE,
    description: "24 hours after watching, 30 days if unwatched.",
  },
] as const;
const viewers = [
  { value: "anyone", label: "Anyone" },
  { value: "requester", label: "Original requester" },
] as const;

export function Source({ source }: { source?: string }) {
  if (!source) return null;
  return (
    <small className={styles.source}>
      <LockKeyhole size={14} aria-hidden />
      Managed by {source === "environment" ? "environment variables" : "YAML"}
    </small>
  );
}

export type PolicyDraft = Partial<
  Pick<GetSetupResponse, "retention" | "adultEnabled" | "requesterOnly">
>;
export function LibrarySettings({
  draft,
  setDraft,
  saving,
  setup,
  managed,
  setupOnly = false,
}: {
  setup: GetSetupResponse;
  draft: PolicyDraft;
  setDraft: (draft: PolicyDraft) => void;
  saving: boolean;
  managed: Record<string, string>;
  setupOnly?: boolean;
}) {
  const current = { ...setup, ...draft };
  const policy = policies.find((option) => option.policy === current.retention) ?? policies[0];
  function update(change: typeof draft) {
    const next = { ...draft, ...change };
    for (const key of Object.keys(next) as (keyof typeof draft)[]) {
      if (next[key] === setup[key]) delete next[key];
    }
    setDraft(next);
  }

  return (
    <>
      <section className={styles.section}>
        <SectionHeading
          icon={History}
          title="Automatic cleanup"
          text="Watch history determines whose Jellyfin playback starts the cleanup timer. Choose Anyone for a shared TV account or Original requester to wait for the person who requested the title."
        />
        <div className={styles.row}>
          <div>
            <h3>Keep downloads</h3>
            <div className={styles.policyCopy}>
              <p aria-live="polite">{policy.description}</p>
              {policies.map((option) => (
                <p key={option.value} aria-hidden="true">
                  {option.description}
                </p>
              ))}
            </div>
            <Source source={managed.retention} />
          </div>
          <Select
            label="Retention policy"
            options={policies}
            disabled={saving || !!managed.retention}
            value={policy.value}
            onValueChange={(value) =>
              update({ retention: policies.find((option) => option.value === value)?.policy })
            }
          />
        </div>
        <div className={styles.row}>
          <div>
            <h3>Watch history</h3>
            <Source source={managed.history} />
          </div>
          <Select
            label="Watched by"
            options={viewers}
            disabled={saving || !!managed.history}
            value={current.requesterOnly ? "requester" : "anyone"}
            onValueChange={(value) => update({ requesterOnly: value === "requester" })}
          />
        </div>
      </section>
      {!setupOnly && (
        <section className={styles.section}>
          <h2>
            <Eye aria-hidden />
            Discovery
          </h2>
          <div className={styles.toggle}>
            <Switch
              label="Allow adult mode"
              description="Adds an 18+ button next to the account menu for everyone."
              checked={current.adultEnabled}
              disabled={saving || !!managed.adult}
              onCheckedChange={(adultEnabled) => update({ adultEnabled })}
            />
            <Source source={managed.adult} />
          </div>
        </section>
      )}
    </>
  );
}
