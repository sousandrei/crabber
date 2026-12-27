import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import type { ActivityUnit } from "../../api/generated/crabber/v1/selection_pb";
import { useActivity } from "../activity/useActivity";

function firstAvailable(units: ActivityUnit[], id: string) {
  return units
    .filter((unit) => unit.title?.id === id && unit.inJellyfin)
    .sort((a, b) => (a.season ?? 0) - (b.season ?? 0) || (a.episode ?? 0) - (b.episode ?? 0))[0];
}

// Mixed Jellyfin libraries can expose a playable episode without a series page.
export function usePlayback(id: string, direct: string | undefined, downloaded: boolean) {
  const { api } = useSession();
  const activity = useActivity(id, !direct && downloaded);
  const item =
    !direct && downloaded && !activity.isPlaceholderData
      ? firstAvailable(activity.data?.units ?? [], id)
      : undefined;
  const playback = useQuery({
    queryKey: ["title", id, "playback", item?.mediaId],
    enabled: !!item,
    queryFn: ({ signal }) => api.discovery.getTitle({ id: item?.mediaId }, { signal }),
    refetchInterval: ({ state }) => (state.data?.watchUrl ? false : 30000),
  });

  const episode =
    item?.season !== undefined && item.episode !== undefined
      ? `S${String(item.season).padStart(2, "0")}E${String(item.episode).padStart(2, "0")}`
      : undefined;
  return {
    url: direct || playback.data?.watchUrl,
    label: episode ? `Watch ${episode} on Jellyfin` : "Watch on Jellyfin",
  };
}
