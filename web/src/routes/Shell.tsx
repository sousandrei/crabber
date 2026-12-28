import {
  Outlet,
  useLocation,
  useNavigate,
  useRouter,
  useRouterState,
} from "@tanstack/react-router";
import type { MouseEvent } from "react";
import { SessionContext, useSession } from "../api/context";
import { finished } from "../features/activity/status";
import { useCatalogActivity } from "../features/activity/useActivity";
import { DownloadContext, useDownloads } from "../features/activity/useDownloads";
import { NavigationBar } from "../features/navigation/NavigationBar";
import styles from "./Shell.module.css";

declare module "@tanstack/react-router" {
  interface HistoryState {
    adultCatalog?: boolean;
  }
}

const links = { discover: "/", media: "/media", activity: "/activity" } as const;

export function Shell() {
  const session = useSession();
  const { username, signOut, administrator, adultEnabled } = session;
  const downloads = useDownloads();
  const navigate = useNavigate();
  const router = useRouter();
  const { pathname, search, state } = useLocation();
  // A new location can arrive before the previous search or title unmounts.
  const switching = useRouterState({
    select: ({ location, resolvedLocation }) =>
      !!resolvedLocation && !!location.state.adultCatalog !== !!resolvedLocation.state.adultCatalog,
  });
  const adult = adultEnabled && !!state.adultCatalog;
  const active = downloads.snapshot?.downloads.filter((job) => !finished(job.progress)) ?? [];
  const activity = useCatalogActivity(adult, active.length ? downloads.snapshot : undefined);
  const visible = new Set(activity.data?.units.map((unit) => unit.mediaId));
  const catalog = { adultCatalog: adult };
  const current =
    pathname === "/media"
      ? "media"
      : pathname === "/activity"
        ? "activity"
        : pathname === "/" || pathname.startsWith("/collection/")
          ? "discover"
          : null;
  const query = pathname === "/search" ? (search.q ?? "") : "";

  const heading: Record<string, string> = {
    "/": "Discover",
    "/media": "My Media",
    "/activity": "Activity",
    "/search": "Search",
    "/settings": "Administration",
  };
  const page = heading[pathname] ?? (current === "discover" ? "Discover" : "Page not found");

  function find(q: string) {
    if (q === query) return;
    if (q)
      void navigate({
        to: "/search",
        search: { q },
        state: catalog,
        replace: pathname === "/search",
      });
    else void navigate({ to: "/", state: catalog, replace: true });
  }

  function follow(event: MouseEvent) {
    if (
      event.defaultPrevented ||
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;
    const link = event.target instanceof Element ? event.target.closest("a") : null;
    if (
      !link ||
      link.target ||
      link.origin !== location.origin ||
      !link.getAttribute("href")?.startsWith("/")
    )
      return;
    event.preventDefault();
    const browsing =
      link.pathname === "/" ||
      link.pathname === "/media" ||
      link.pathname === "/activity" ||
      link.pathname.startsWith("/title/") ||
      link.pathname.startsWith("/collection/");
    void router.navigate({
      href: link.pathname + link.search + link.hash,
      state: browsing ? catalog : {},
    });
  }

  return (
    <div className={styles.shell} onClickCapture={follow}>
      <a className={styles.skip} href="#main-content">
        Skip to content
      </a>
      <NavigationBar
        current={current}
        links={links}
        activeDownloads={active.filter((job) => job.mediaIds.some((id) => visible.has(id))).length}
        username={username}
        query={query}
        adult={adult}
        onCatalogChange={
          adultEnabled
            ? () =>
                void navigate({
                  to: pathname === "/media" || pathname === "/activity" ? pathname : "/",
                  state: { adultCatalog: !adult },
                })
            : undefined
        }
        searchScope={`${pathname}:${adult}`}
        onSearch={find}
        onSettings={administrator ? () => void navigate({ to: "/settings" }) : undefined}
        onSignOut={signOut}
      />
      <main id="main-content" tabIndex={-1} className={styles.content}>
        {!pathname.startsWith("/title/") && (
          <>
            <title>{`${page} · Crabber`}</title>
            {pathname !== "/settings" && current !== "media" && (
              <h1 className={current === "activity" ? undefined : styles.srOnly}>{page}</h1>
            )}
          </>
        )}
        <DownloadContext.Provider value={downloads}>
          <SessionContext.Provider value={{ ...session, adult }}>
            {state.adultCatalog && !adultEnabled ? (
              <a href="/">Adult mode is off. Return to Discover</a>
            ) : (
              !switching && <Outlet key={adult ? "adult" : "general"} />
            )}
          </SessionContext.Provider>
        </DownloadContext.Provider>
      </main>
    </div>
  );
}
