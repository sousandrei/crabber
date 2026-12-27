import { useState } from "react";
import { useToast } from "../../../components/Toast/Toast";
import { type Episode, type Season, SeasonList } from "./SeasonList";

function episode(
  season: number,
  number: number,
  title: string,
  duration: string,
  state: Episode["state"],
): Episode {
  return { id: `${season}-${number}`, number, title, duration, state };
}
const previous = [
  episode(1, 1, "The Appointment", "51m", "ready"),
  episode(1, 2, "A Private Dinner", "45m", "ready"),
  episode(1, 3, "On the Record", "49m", "ready"),
  episode(1, 4, "The Vote", "56m", "ready"),
];
const pack = {
  id: "season-pack",
  affected: previous.map((item) => `S1 E${item.number} · ${item.title}`),
};
const initial: Season[] = [
  {
    id: "second",
    number: 2,
    future: true,
    ongoing: true,
    episodes: [
      episode(2, 1, "New Business", "48m", "external"),
      episode(2, 2, "The Empty Chair", "46m", "ready"),
      { ...episode(2, 3, "A Question of Trust", "52m", "downloading"), progress: 64 },
      episode(2, 4, "The Minutes", "44m", "available"),
      episode(2, 5, "A Motion to Adjourn", "50m", "waiting"),
    ],
  },
  { id: "first", number: 1, episodes: previous, pack, future: false },
];

export function SeasonExample() {
  const [seasons, setSeasons] = useState(initial);
  const notify = useToast();

  function download(id: string) {
    setSeasons((rows) =>
      rows.map((season) => ({
        ...season,
        future: season.future || (season.id === id && season.ongoing === true),
        episodes: season.episodes.map((item) => {
          if (item.state !== "available" || (item.id !== id && season.id !== id)) return item;
          return { ...item, state: item.id === "2-5" ? "waiting" : "searching" };
        }),
      })),
    );
  }

  function remove(id: string) {
    setSeasons((rows) =>
      rows.map((season) => {
        const entirePack = season.pack?.id === id;
        return {
          ...season,
          pack: entirePack ? undefined : season.pack,
          episodes: season.episodes.map((item) =>
            entirePack || item.id === id ? { ...item, state: "available" } : item,
          ),
        };
      }),
    );
  }

  return (
    <SeasonList
      seasons={seasons}
      onWatch={(item) =>
        notify({
          tone: "info",
          title: item.title,
          description: "Preview only. Watch opens Jellyfin.",
        })
      }
      onDownload={download}
      onCancel={remove}
      onDelete={remove}
      onStopFuture={(id) =>
        setSeasons((rows) =>
          rows.map((season) => (season.id === id ? { ...season, future: false } : season)),
        )
      }
    />
  );
}
