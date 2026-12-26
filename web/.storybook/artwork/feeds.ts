import eclipse from "./eclipse.jpg";
import hollow from "./hollow.jpg";
import north from "./north.jpg";
import { titles } from "./titles";
import velvet from "./velvet.jpg";

const [sirocco, tide, june, committee] = titles;
function preview(item: { title: string; src: string; year: number }) {
  return { ...item, href: item.src };
}

export const movies = [sirocco, tide, june, { title: "North", year: 2025, src: north }].map(
  preview,
);
export const series = [
  committee,
  { title: "Velvet", year: 2026, src: velvet },
  { title: "Hollow", year: 2024, src: hollow },
  { title: "Eclipse", year: 2025, src: eclipse },
].map(preview);
