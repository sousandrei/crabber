import { useEffect, useState } from "react";
import { movies, series } from "../../../.storybook/artwork/feeds";
import { MediaCarousel } from "../media/MediaCarousel";
import { type Destination, NavigationBar } from "./NavigationBar";
import styles from "./NavigationBar.stories.module.css";

const links = { discover: "#discover", media: "#media", activity: "#activity" };
function page(): Destination {
  if (location.hash === links.media) return "media";
  if (location.hash === links.activity) return "activity";
  return "discover";
}

function Content({
  term,
  current,
  viewer,
}: {
  term: string;
  current: Destination;
  viewer: boolean;
}) {
  if (term) {
    const results = [...movies, ...series].filter((item) =>
      item.title.toLowerCase().includes(term.toLowerCase()),
    );
    return results.length ? (
      <MediaCarousel title={`Results for “${term}”`} items={results} />
    ) : (
      <p role="status">No titles found for “{term}”.</p>
    );
  }
  if (current === "media") return <MediaCarousel title="My Media" items={movies.slice(0, 2)} />;
  if (current === "activity")
    return viewer ? (
      <p>No active downloads.</p>
    ) : (
      <MediaCarousel title="Activity" items={movies.slice(1, 3)} />
    );
  return (
    <>
      <MediaCarousel title="Trending movies" items={movies} />
      <MediaCarousel title="Trending series" items={series} />
    </>
  );
}

export function NavigationExample({ top = false, viewer = false, embedded = false }) {
  const [route, setRoute] = useState(() => ({ current: page(), revision: 0 }));
  const { current } = route;
  const [term, search] = useState("");
  const [notice, setNotice] = useState("");
  useEffect(() => {
    function change() {
      setRoute(({ revision }) => ({ current: page(), revision: revision + 1 }));
      search("");
      setNotice("");
    }
    window.addEventListener("hashchange", change);
    return () => window.removeEventListener("hashchange", change);
  }, []);

  function filter(query: string) {
    search(query);
    if (location.hash === links[current] && query)
      history.replaceState(null, "", location.pathname + location.search);
  }
  const Wrapper = embedded ? "div" : "main";

  return (
    <div className={embedded ? styles.embedded : styles.preview} data-top={top}>
      <NavigationBar
        key={route.revision}
        current={term ? null : current}
        links={links}
        activeDownloads={viewer ? 0 : 2}
        username="Sousa"
        onSearch={filter}
        onSettings={viewer ? undefined : () => setNotice("Administration preview")}
        onSignOut={() => setNotice("Sign out preview")}
      />
      <Wrapper className={styles.content}>
        {notice && <p role="status">{notice}</p>}
        {(!embedded || term) && <Content current={current} viewer={viewer} term={term} />}
      </Wrapper>
    </div>
  );
}
