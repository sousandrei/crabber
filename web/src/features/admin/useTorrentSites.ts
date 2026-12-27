import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";

export function useTorrentSites(enabled = true) {
  const { api } = useSession();
  return useQuery({
    enabled,
    staleTime: 300000,
    queryKey: ["community"],
    queryFn: async ({ signal }) => {
      const cached = await api.setup.listIndexers({ supported: true }, { signal });
      if (cached.definitions.length) return cached.definitions;
      const refreshed = await api.setup.listIndexers(
        { supported: true, refresh: true },
        { signal },
      );
      if (!refreshed.definitions.length) throw new Error("Empty torrent catalog");
      return refreshed.definitions;
    },
    retry: false,
  });
}
