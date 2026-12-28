import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";

// Refresh the open title while Jellyfin indexes it. A series always links
// to the series page, where Jellyfin owns episode choice and resume state.
export function usePlayback(id: string, direct: string | undefined, downloaded: boolean) {
  const { api, adult } = useSession();
  useQuery({
    queryKey: ["title", id, adult],
    enabled: !direct && downloaded,
    queryFn: ({ signal }) => api.discovery.getTitle({ id, adult }, { signal }),
    refetchInterval: ({ state }) => (state.data?.watchUrl ? false : 15000),
  });
  return { url: direct, label: "Watch" };
}
