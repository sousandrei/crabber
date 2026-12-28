import { useQuery } from "@tanstack/react-query";
import { useContext } from "react";
import { useSession } from "../../api/context";
import type { WatchDownloadsResponse } from "../../api/generated/crabber/v1/download_pb";
import { finished } from "./status";
import { DownloadContext } from "./useDownloads";

export function useActivity() {
  const { adult, downloadsConfigured } = useSession();
  const { snapshot } = useContext(DownloadContext);
  return useCatalogActivity(adult, downloadsConfigured ? snapshot : undefined, true);
}

export function useCatalogActivity(
  adult: boolean,
  snapshot?: WatchDownloadsResponse,
  polling = false,
) {
  const { api } = useSession();
  const jobs = snapshot?.downloads.map((job) => [job.id, job.mediaIds, finished(job.progress)]);
  const complete = new Set(
    snapshot?.downloads.flatMap((job) => (finished(job.progress) ? job.mediaIds : [])),
  );

  return useQuery({
    queryKey: ["selections", "activity", adult, jobs],
    enabled: !!snapshot,
    queryFn: ({ signal }) => api.selections.listActivity({ adult }, { signal }),
    placeholderData: (previous, query) => (query?.queryKey[2] === adult ? previous : undefined),
    refetchInterval: ({ state }) => {
      if (!polling) return false;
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
