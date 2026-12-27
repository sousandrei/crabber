import { useQuery } from "@tanstack/react-query";
import { useContext } from "react";
import { useSession } from "../../api/context";
import { finished } from "./status";
import { DownloadContext } from "./useDownloads";

export function useActivity(titleId?: string, enabled = true) {
  const { api, downloadsConfigured } = useSession();
  const { snapshot } = useContext(DownloadContext);
  const jobs = snapshot?.downloads.map((job) => [job.id, job.mediaIds, finished(job.progress)]);
  const complete = new Set(
    snapshot?.downloads.flatMap((job) => (finished(job.progress) ? job.mediaIds : [])),
  );

  return useQuery({
    queryKey: ["selections", "activity", jobs],
    enabled: enabled && downloadsConfigured && !!snapshot,
    queryFn: ({ signal }) => api.selections.listActivity({}, { signal }),
    placeholderData: (previous) => previous,
    refetchInterval: ({ state }) => {
      if (
        titleId &&
        state.data?.units.some((unit) => unit.title?.id === titleId && unit.inJellyfin)
      )
        return false;
      const indexing = state.data?.units.some(
        (unit) =>
          (!titleId || unit.title?.id === titleId) &&
          complete.has(unit.mediaId) &&
          !unit.inJellyfin,
      );
      if (!indexing) return 60000;
      return state.dataUpdateCount < 15 ? 10000 : 60000;
    },
  });
}
