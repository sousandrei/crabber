import type { ActivityUnit, CleanupDownload } from "../../api/generated/crabber/v1/selection_pb";
import { bytes } from "../capacity/sizes";
import { episodes } from "./rows";

export function cleanupChoices(downloads: CleanupDownload[], units: ActivityUnit[]) {
  const byId = new Map(units.map((unit) => [unit.mediaId, unit]));

  return downloads.flatMap((download) => {
    const { downloadId, mediaIds, estimatedBytes } = download;
    const labels = new Set<string>();
    for (const id of mediaIds) {
      const unit = byId.get(id);
      // The activity snapshot and the eligibility review can arrive in either order.
      if (!unit?.title?.displayTitle || unit.completedDownloadId !== downloadId) return [];
      labels.add([unit.title.displayTitle, episodes([unit])].filter(Boolean).join(" · "));
    }
    if (!mediaIds.length || labels.size !== mediaIds.length) return [];

    const pack = mediaIds.length > 1 ? "Whole pack · " : "";
    const label = `${pack}${bytes(estimatedBytes)}\n${[...labels].join("\n")}`;
    return [{ download, label, key: JSON.stringify([downloadId, mediaIds]) }];
  });
}
