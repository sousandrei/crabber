import type { MediaFactsProps } from "../../src/features/media/MediaFacts";
import eclipse from "./eclipse.jpg";
import hollow from "./hollow.jpg";
import north from "./north.jpg";
import { titles } from "./titles";
import velvet from "./velvet.jpg";

const [sirocco, tide, june, committee] = titles;
function preview(item: MediaFactsProps & { title: string; src: string }) {
  return { ...item, href: item.src };
}

export const movies = [
  sirocco,
  tide,
  june,
  { title: "North", year: 2025, runtime: "2h 12m", rating: 7.9, src: north },
].map(preview);
export const series = [
  committee,
  { title: "Velvet", year: 2026, runtime: "55m/ep", rating: 8.1, src: velvet },
  { title: "Hollow", year: 2024, runtime: "44m/ep", rating: 7.8, src: hollow },
  { title: "Eclipse", year: 2025, runtime: "50m/ep", rating: 8.4, src: eclipse },
].map(preview);
