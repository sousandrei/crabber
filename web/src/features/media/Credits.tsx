import { ScrollArea } from "@base-ui/react/scroll-area";
import { Play } from "lucide-react";
import { useState } from "react";
import type {
  CastMember,
  GetTitleExtrasResponse,
  SourceRating,
} from "../../api/generated/crabber/v1/discovery_pb";
import styles from "./Credits.module.css";

type Props = { extras: GetTitleExtrasResponse; series?: boolean };

function languageName(code?: string) {
  if (!code) return;
  try {
    return new Intl.DisplayNames(["en"], { type: "language", fallback: "none" }).of(code) ?? code;
  } catch {
    return code;
  }
}

export function DetailsLine({
  extras,
  language,
}: {
  extras?: GetTitleExtrasResponse;
  language?: string;
}) {
  return (
    <>
      {extras?.certification && <span className={styles.certificate}>{extras.certification}</span>}
      {language && <span>{languageName(language)}</span>}
      {extras?.status && <span>{extras.status}</span>}
    </>
  );
}

function scoreText({ source, value }: SourceRating) {
  if (source === "Rotten Tomatoes") return `${Math.round(value)}%`;
  if (source === "Metacritic") return Math.round(value);
  return value.toFixed(1);
}

export function Scores({ extras, series }: Props) {
  if (!extras.ratings.length) return null;
  return (
    <ul aria-label="Ratings" className={styles.scores}>
      {extras.ratings.slice(0, 3).map((r) => {
        const link =
          r.source === "IMDb" && /^tt\d+$/.test(extras.imdbId)
            ? `https://www.imdb.com/title/${extras.imdbId}/`
            : r.source === "TMDB" && extras.tmdbId
              ? `https://www.themoviedb.org/${series ? "tv" : "movie"}/${extras.tmdbId}`
              : undefined;
        const content = (
          <>
            <span>{r.source}</span> <strong>{scoreText(r)}</strong>
          </>
        );
        return (
          <li key={r.source} title={r.votes ? `${r.votes.toLocaleString()} votes` : undefined}>
            {link ? (
              <a href={link} target="_blank" rel="noreferrer">
                {content}
              </a>
            ) : (
              content
            )}
          </li>
        );
      })}
    </ul>
  );
}

export function Credits({ extras, series }: Props) {
  const { filmmaker, studio, network, nextDate, nextEpisode, trailerId } = extras;
  const trailer = /^[\w-]{11}$/.test(trailerId);
  if (!studio && !filmmaker && !network && !nextDate && !trailer) return null;
  return (
    <div className={styles.credits}>
      {filmmaker && (
        <span>
          {series ? "Created" : "Directed"} by <strong>{filmmaker}</strong>
        </span>
      )}
      {studio && (
        <span>
          Studio <strong>{studio}</strong>
        </span>
      )}
      {network && <strong>{network}</strong>}
      {nextDate && (
        <span>
          Next · {nextEpisode} on <time dateTime={nextDate}>{nextDate}</time>
        </span>
      )}
      {trailer && (
        <a href={`https://www.youtube.com/watch?v=${trailerId}`} target="_blank" rel="noreferrer">
          <Play size={14} fill="currentColor" aria-hidden />
          Watch trailer
        </a>
      )}
    </div>
  );
}

function Portrait({ person }: { person: CastMember }) {
  const [failed, setFailed] = useState(false);
  return (
    <li>
      {person.portrait && !failed ? (
        <img
          loading="lazy"
          decoding="async"
          src={person.portrait}
          alt=""
          referrerPolicy="no-referrer"
          onError={() => setFailed(true)}
        />
      ) : (
        <span aria-hidden className={styles.placeholder}>
          {person.name
            .split(" ")
            .slice(0, 2)
            .map((n) => n[0])
            .join("")}
        </span>
      )}
      <strong>{person.name}</strong>
      {person.character && <span>{person.character}</span>}
    </li>
  );
}

export function Cast({ people }: { people: CastMember[] }) {
  return (
    <div className={styles.cast}>
      <h2>Cast</h2>
      <ScrollArea.Root>
        <ScrollArea.Viewport aria-label="Cast" className={styles.viewport}>
          <ScrollArea.Content>
            <ul>
              {people.map((p) => (
                <Portrait key={p.name + p.character + p.portrait} person={p} />
              ))}
            </ul>
          </ScrollArea.Content>
        </ScrollArea.Viewport>
      </ScrollArea.Root>
    </div>
  );
}
