import { Outlet, useLocation, useNavigate, useRouter } from "@tanstack/react-router";
import type { MouseEvent } from "react";
import { useSession } from "../api/context";
import { finished } from "../features/activity/status";
import { DownloadContext, useDownloads } from "../features/activity/useDownloads";
import { NavigationBar } from "../features/navigation/NavigationBar";
import styles from "./Shell.module.css";

const links = { discover: "/", media: "/media", activity: "/activity" } as const;

export function Shell() {
  const { username, signOut, administrator } = useSession();
  const downloads = useDownloads();
  const navigate = useNavigate();
  const router = useRouter();
  const { pathname, search } = useLocation();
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
    if (q) void navigate({ to: "/search", search: { q }, replace: pathname === "/search" });
    else void navigate({ to: "/", replace: true });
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
    void router.navigate({ href: link.pathname + link.search + link.hash });
  }

  return (
    <div className={styles.shell} onClickCapture={follow}>
      <a className={styles.skip} href="#main-content">
        Skip to content
      </a>
      <NavigationBar
        current={current}
        links={links}
        activeDownloads={
          downloads.snapshot?.downloads.filter((d) => !finished(d.progress)).length ?? 0
        }
        username={username}
        query={query}
        searchScope={pathname}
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
          <Outlet />
        </DownloadContext.Provider>
      </main>
    </div>
  );
}
