import { SegmentedControl } from "../../../components/SegmentedControl/SegmentedControl";
import { Select } from "../../../components/Select/Select";
import styles from "./DownloadFields.module.css";

const qualities = ["720p", "1080p", "4K", "Max"] as const;
const fallbackLabels = {
  wait: "Wait for selected quality",
  lower: "Accept lower quality",
  upgrade: "Accept lower quality and upgrade",
};
const retentionLabels = {
  inherit: "Use library settings",
  forever: "Keep forever",
  balanced: "Balanced",
  space: "Save space",
};

export type DownloadPreferences = {
  quality: (typeof qualities)[number];
  language: string;
  fallback: keyof typeof fallbackLabels;
  retention: keyof typeof retentionLabels;
};

export const defaults: DownloadPreferences = {
  quality: "1080p",
  language: "Original",
  fallback: "lower",
  retention: "inherit",
};

export type OptionsProps = {
  value: DownloadPreferences;
  onChange: (next: DownloadPreferences) => void;
  languages: readonly string[];
  showRetention?: boolean;
};

function options<T extends string>(labels: Record<T, string>) {
  return (Object.keys(labels) as T[]).map((value) => ({ value, label: labels[value] }));
}
const presets = qualities.map((value) => ({ value, label: value }));
const fallbackOptions = options(fallbackLabels);
const retentionOptions = options(retentionLabels);

const cleanup = {
  inherit: "",
  forever: "Keep this title until someone deletes it.",
  balanced: "Remove 7 days after watching, or after 90 days if unwatched.",
  space: "Remove 24 hours after watching, or after 30 days if unwatched.",
};

export function DownloadFields({ value, onChange, languages, showRetention = true }: OptionsProps) {
  const audio = ["Original", ...languages].map((language) => ({
    label: language,
    value: language,
  }));
  return (
    <div className={styles.fields}>
      <SegmentedControl
        label="Video quality"
        options={presets}
        value={value.quality}
        onValueChange={(quality) => onChange({ ...value, quality })}
      />
      {value.quality === "Max" && (
        <small>Includes high-bitrate remuxes, which can use more disk space.</small>
      )}
      <Select
        label="If unavailable"
        options={fallbackOptions}
        value={value.fallback}
        onValueChange={(fallback) => onChange({ ...value, fallback })}
      />
      <Select
        label="Audio language"
        options={audio}
        value={value.language}
        onValueChange={(language) => onChange({ ...value, language })}
      />
      {showRetention && (
        <Select
          label="Retention"
          options={retentionOptions}
          value={value.retention}
          onValueChange={(retention) => onChange({ ...value, retention })}
        />
      )}
      {showRetention && cleanup[value.retention] && <small>{cleanup[value.retention]}</small>}
    </div>
  );
}
