import { ScrollArea } from "@base-ui/react/scroll-area";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { type ComponentProps, type KeyboardEvent, useId, useRef } from "react";
import { IconButton } from "../../components/IconButton/IconButton";
import { MediaCard } from "./MediaCard";
import styles from "./MediaCarousel.module.css";

type MediaCarouselProps = {
  title: string;
  collection?: string;
  items: readonly ComponentProps<typeof MediaCard>[];
};

function navigate(event: KeyboardEvent<HTMLUListElement>) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const { key, currentTarget: list, target } = event;
  if (!(target instanceof HTMLAnchorElement)) return;

  const item = target.closest("li");
  let next: Element | null | undefined;
  switch (key) {
    case "ArrowRight":
      next = item?.nextElementSibling;
      break;
    case "ArrowLeft":
      next = item?.previousElementSibling;
      break;
    case "Home":
      next = list.firstElementChild;
      break;
    case "End":
      next = list.lastElementChild;
      break;
    default:
      return;
  }

  event.preventDefault();
  const reverse = key === "ArrowLeft" || key === "End";
  while (next && !next.querySelector("a"))
    next = reverse ? next.previousElementSibling : next.nextElementSibling;
  next?.querySelector("a")?.focus({ preventScroll: true });
  next?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

export function MediaCarousel({ title, items, collection }: MediaCarouselProps) {
  const heading = useId();
  const viewport = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLUListElement>(null);

  function move(direction: 1 | -1) {
    const row = track.current;
    const view = viewport.current;
    if (!row || !view) return;

    // The final stop can be a partial step when the last card aligns to the right.
    const first = row.firstElementChild;
    const second = first?.nextElementSibling;
    if (!first || !second) return;

    const step = second.getBoundingClientRect().left - first.getBoundingClientRect().left;
    if (step <= 0) return;

    const position = (view.scrollLeft + direction) / step;
    const index = direction === 1 ? Math.ceil(position) : Math.floor(position);
    const page = Math.max(1, Math.round(view.clientWidth / step));
    view.scrollTo({
      behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
      left: (index + direction * (page - 1)) * step,
    });
  }

  if (!items.length) return null;

  return (
    <ScrollArea.Root
      role="region"
      className={styles.carousel}
      overflowEdgeThreshold={1}
      render={({ children, ...props }, state) => (
        <section {...props} aria-labelledby={heading} aria-roledescription="carousel">
          <div className={styles.heading}>
            <h2 id={heading}>{title}</h2>
            {collection && (
              <a className={styles.all} href={collection} aria-label={`View all ${title}`}>
                View all
              </a>
            )}
            {state.hasOverflowX && (
              <div className={styles.controls}>
                <IconButton
                  icon={ChevronLeft}
                  label={`Previous in ${title}`}
                  focusableWhenDisabled
                  disabled={!state.overflowXStart}
                  onClick={() => move(-1)}
                />
                <IconButton
                  icon={ChevronRight}
                  label={`Next in ${title}`}
                  focusableWhenDisabled
                  disabled={!state.overflowXEnd}
                  onClick={() => move(1)}
                />
              </div>
            )}
          </div>
          {children}
        </section>
      )}
    >
      <ScrollArea.Viewport
        ref={viewport}
        data-scroll-restoration-id={title}
        className={styles.viewport}
        tabIndex={-1}
      >
        <ScrollArea.Content>
          <ul data-posters={!!collection} ref={track} className={styles.track} onKeyDown={navigate}>
            {items.map((item, index) => (
              <li key={item.href ?? `${item.title}-${index}`}>
                <MediaCard {...item} />
              </li>
            ))}
          </ul>
        </ScrollArea.Content>
      </ScrollArea.Viewport>
    </ScrollArea.Root>
  );
}
