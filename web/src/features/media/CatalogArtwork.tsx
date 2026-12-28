import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useSession } from "../../api/context";
import { ArtworkKind, type Title } from "../../api/generated/crabber/v1/discovery_pb";
import { Artwork } from "../../components/Artwork/Artwork";
import { Skeleton } from "../../components/Skeleton/Skeleton";

export function useImage(title?: Title, visible = true, poster = false) {
  const { api, adult } = useSession();
  const id = title?.id;
  const kind =
    title?.hasBackground && !(poster && title.hasPoster)
      ? ArtworkKind.BACKGROUND
      : ArtworkKind.POSTER;
  const enabled = Boolean(id && (title?.hasBackground || title?.hasPoster));
  const { data, isPending } = useQuery({
    queryKey: ["artwork", id, kind, adult],
    enabled: enabled && visible,
    staleTime: Infinity,
    queryFn: async ({ signal }) => {
      const image = await api.discovery.getArtwork({ id, kind, adult }, { signal });
      return new Blob([new Uint8Array(image.data)], { type: image.contentType });
    },
  });
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!data) {
      setUrl(undefined);
      return;
    }
    const src = URL.createObjectURL(data);
    setUrl(src);
    return () => URL.revokeObjectURL(src);
  }, [data]);
  return { url, loading: enabled && (isPending || Boolean(data && !url)) };
}

export function CatalogArtwork({ title, poster = false }: { title: Title; poster?: boolean }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [visible, setVisible] = useState(false);
  const { loading, url } = useImage(title, visible, poster);
  useEffect(() => {
    const target = ref.current;
    if (!target || visible) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setVisible(true);
      },
      { rootMargin: "200px" },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [visible]);

  return (
    <span ref={ref} style={{ display: "block", aspectRatio: poster ? "2/3" : "16/9" }}>
      {loading ? (
        <Skeleton height="100%" borderRadius={20} />
      ) : (
        <Artwork format={poster ? "poster" : "wide"} src={url} alt="" />
      )}
    </span>
  );
}
