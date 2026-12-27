import { useState } from "react";
import { titles } from "../../../.storybook/artwork/titles";
import { Button } from "../../components/Button/Button";
import { DownloadItem } from "./DownloadItem";

const samples = [
  {
    ...titles[0],
    state: "downloading",
    percent: 64,
    size: "3.2 of 5 GB",
    speed: "12 MB/s",
    eta: "2m 30s left",
  },
  {
    ...titles[3],
    title: "The Committee · Season 1",
    episodes: [
      "E1 · The Appointment",
      "E2 · A Private Dinner",
      "E3 · On the Record",
      "E4 · The Vote",
    ],
    state: "stalled",
    percent: 82,
    size: "8.2 of 10 GB",
    message: "Waiting for peers",
  },
  { ...titles[1], state: "processing", message: "Unpacking files" },
  { ...titles[2], state: "unavailable", message: "Waiting for qBittorrent to reconnect" },
] as const;

export function DownloadExample({ single = false }: { single?: boolean }) {
  const initial = single ? samples.slice(0, 1) : samples;
  const [items, setItems] = useState([...initial]);
  return (
    <div>
      {items.map((item) => (
        <DownloadItem
          key={item.title}
          {...item}
          onRemove={() => setItems((current) => current.filter((other) => other !== item))}
        />
      ))}
      {items.length < initial.length && (
        <Button variant="ghost" onClick={() => setItems([...initial])}>
          Reset demo
        </Button>
      )}
    </div>
  );
}
