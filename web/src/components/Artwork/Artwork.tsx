import { ImageOff } from "lucide-react";
import { useState } from "react";
import { Skeleton } from "../Skeleton/Skeleton";
import styles from "./Artwork.module.css";

export type ArtworkProps = { src?: string; alt: string; format?: "wide" | "poster" };

function Image({ src, alt }: Required<Pick<ArtworkProps, "src" | "alt">>) {
  const [state, setState] = useState<"loading" | "ready" | "failed">("loading");

  if (state === "failed") return <Fallback alt={alt} />;

  return (
    <>
      {state === "loading" && <Skeleton height="100%" borderRadius="inherit" />}
      <img
        src={src}
        alt={alt}
        loading="lazy"
        decoding="async"
        data-ready={state === "ready"}
        onLoad={() => setState("ready")}
        onError={() => setState("failed")}
      />
    </>
  );
}

function Fallback({ alt }: { alt: string }) {
  return (
    <span className={styles.fallback} aria-hidden={!alt}>
      <ImageOff size={24} aria-hidden />
      {alt && <span>{alt}</span>}
    </span>
  );
}

export function Artwork({ src, alt, format = "wide" }: ArtworkProps) {
  return (
    <span className={styles.artwork} data-format={format}>
      {src ? <Image key={src} src={src} alt={alt} /> : <Fallback alt={alt} />}
    </span>
  );
}
