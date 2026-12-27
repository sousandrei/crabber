import june from "./june.jpg";
import sirocco from "./sirocco.jpg";
import committee from "./the-committee.jpg";
import tide from "./tide.jpg";

export const titles = [
  { title: "Sirocco", year: 2025, runtime: "1h 52m", rating: 8.2, src: sirocco },
  { title: "Tide", year: 2024, runtime: "1h 38m", rating: 7.6, src: tide },
  { title: "June", year: 2026, runtime: "2h 4m", rating: 8.5, src: june },
  { title: "The Committee", year: 2025, runtime: "48m/ep", rating: 8.7, src: committee },
] as const;
