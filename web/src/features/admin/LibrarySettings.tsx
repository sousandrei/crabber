import { Eye, History, LockKeyhole } from "lucide-react";
import { useState } from "react";
import {
  type GetSetupResponse,
  RetentionPolicy as Policy,
} from "../../api/generated/crabber/v1/setup_pb";
import { Switch } from "../../components/Choice/Switch";
import { Select } from "../../components/Select/Select";
import styles from "./Administration.module.css";
import { SaveSettings } from "./SaveSettings";

const policies = [
  {
    value: "keep",
    label: "Keep everything",
    policy: Policy.KEEP_EVERYTHING,
    description: "Keep downloads until someone removes them.",
  },
  {
    value: "balanced",
    label: "Balanced",
    policy: Policy.BALANCED,
    description: "Remove watched titles after 7 days and unwatched titles after 90 days.",
  },
  {
    value: "space",
    label: "Save space",
    policy: Policy.SAVE_SPACE,
    description: "Remove watched titles after 24 hours and unwatched titles after 30 days.",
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

export function LibrarySettings({
  setup,
  managed,
}: {
  setup: GetSetupResponse;
  managed: Record<string, string>;
}) {
  const [draft, setDraft] = useState<
    Partial<Pick<GetSetupResponse, "retention" | "adultEnabled" | "requesterOnly">>
  >({});
  const [saving, setSaving] = useState(false);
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
        <h2>
          <History aria-hidden />
          Automatic cleanup
        </h2>
        <div className={styles.row}>
          <div>
            <h3>Keep downloads</h3>
            <p aria-live="polite">{policy.description}</p>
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
            <p>Choose whose Jellyfin playback counts toward cleanup.</p>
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
      <section className={styles.section}>
        <h2>
          <Eye aria-hidden />
          Discovery
        </h2>
        <div className={styles.toggle}>
          <Switch
            label="Allow adult mode"
            description="Let everyone switch to a separate catalog for adult titles."
            checked={current.adultEnabled}
            disabled={saving || !!managed.adult}
            onCheckedChange={(adultEnabled) => update({ adultEnabled })}
          />
          <Source source={managed.adult} />
        </div>
      </section>
      {setup.developmentAuth && (
        <p className={styles.note}>
          Development preview. Saving shared settings requires a Jellyfin administrator.
        </p>
      )}
      {Object.keys(draft).length > 0 && (
        <SaveSettings
          draft={draft}
          preview={setup.developmentAuth}
          saving={saving}
          setSaving={setSaving}
          discard={() => setDraft({})}
        />
      )}
    </>
  );
}
