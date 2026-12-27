import {
  Fallback,
  type GetRequestDefaultsResponse,
  QualityPreset,
} from "../../../api/generated/crabber/v1/selection_pb";
import { RetentionPolicy } from "../../../api/generated/crabber/v1/setup_pb";
import { type DownloadPreferences, defaults } from "./DownloadFields";

const quality = {
  "720p": QualityPreset.HD,
  "1080p": QualityPreset.FULL_HD,
  "4K": QualityPreset.UHD,
  Max: QualityPreset.MAX,
};
const fallback = { wait: Fallback.STRICT, lower: Fallback.ACCEPT_LOWER, upgrade: Fallback.UPGRADE };
export const policies = {
  inherit: RetentionPolicy.UNSPECIFIED,
  forever: RetentionPolicy.KEEP_EVERYTHING,
  balanced: RetentionPolicy.BALANCED,
  space: RetentionPolicy.SAVE_SPACE,
};

const languages: Record<string, string> = {
  en: "English",
  es: "Spanish",
  fr: "French",
  de: "German",
  it: "Italian",
  pt: "Portuguese",
  ja: "Japanese",
  ko: "Korean",
  zh: "Chinese",
  hi: "Hindi",
  ar: "Arabic",
  nl: "Dutch",
  pl: "Polish",
  ru: "Russian",
  tr: "Turkish",
};

export function preferences(
  saved?: GetRequestDefaultsResponse,
  policy?: RetentionPolicy,
): DownloadPreferences {
  return {
    ...defaults,
    language: saved?.language ? (languages[saved.language] ?? saved.language) : defaults.language,
    fallback:
      saved?.fallback === Fallback.STRICT
        ? "wait"
        : saved?.fallback === Fallback.UPGRADE
          ? "upgrade"
          : "lower",
    retention:
      policy === RetentionPolicy.KEEP_EVERYTHING
        ? "forever"
        : policy === RetentionPolicy.BALANCED
          ? "balanced"
          : policy === RetentionPolicy.SAVE_SPACE
            ? "space"
            : "inherit",
  };
}

export function audioChoices(value: string) {
  const choices = Object.values(languages);
  if (value !== defaults.language && !choices.includes(value)) choices.push(value);
  return choices.sort();
}

export function request(id: string, value: DownloadPreferences) {
  const code = Object.entries(languages).find(([, label]) => label === value.language)?.[0];
  return {
    id,
    quality: quality[value.quality],
    fallback: fallback[value.fallback],
    language: value.language === defaults.language ? undefined : (code ?? value.language),
  };
}
