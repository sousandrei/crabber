import { useQuery } from "@tanstack/react-query";
import { useContext } from "react";
import { useSession } from "../../api/context";
import { finished } from "./status";
import { DownloadContext } from "./useDownloads";

export function useActivity() {
  const { api, downloadsConfigured } = useSession();
  const { snapshot } = useContext(DownloadContext);
  const jobs = snapshot?.downloads.map((job) => [job.id, job.mediaIds, finished(job.progress)]);
  const complete = new Set(
    snapshot?.downloads.flatMap((job) => (finished(job.progress) ? job.mediaIds : [])),
  );

  return useQuery({
    queryKey: ["selections", "activity", jobs],
    enabled: downloadsConfigured && !!snapshot,
    queryFn: ({ signal }) => api.selections.listActivity({}, { signal }),
    placeholderData: (previous) => previous,
    refetchInterval: ({ state }) => {
      // A due search can finish without a client event when no release matches.
      const searching = state.data?.units.some(
        (unit) =>
          !unit.submitted &&
          !unit.inJellyfin &&
          unit.nextAttempt !== undefined &&
          Number(unit.nextAttempt) * 1000 <= Date.now(),
      );
      if (searching) return 3000;
      const indexing = state.data?.units.some(
        (unit) => complete.has(unit.mediaId) && !unit.inJellyfin,
      );
      if (!indexing) return 60000;
      return state.dataUpdateCount < 15 ? 10000 : 60000;
    },
  });
}
