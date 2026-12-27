import { useQuery } from "@tanstack/react-query";
import { useSession } from "../../api/context";
import type { GetMediaSizesResponse } from "../../api/generated/crabber/v1/system_pb";
import type { Sizes } from "./sizes";

export function useResources(interval = 30000) {
  const { api } = useSession();
  return useQuery({
    queryKey: ["resources"],
    queryFn: ({ signal }) => api.system.getResources({}, { signal }),
    staleTime: 3000,
    refetchInterval: interval,
    retry: false,
  });
}

const empty: Sizes = new Map();
function index(data: GetMediaSizesResponse): Sizes {
  return new Map(data.files.map((file) => [file.mediaId, file]));
}

export function useFileSizes(mediaIds: string[]) {
  const { api } = useSession();
  const files = useQuery({
    queryKey: ["selections", "sizes", mediaIds],
    queryFn: ({ signal }) => api.system.getMediaSizes({ mediaIds }, { signal }),
    enabled: mediaIds.length > 0,
    select: index,
    staleTime: 15000,
    retry: false,
  });
  return files.data ?? empty;
}
