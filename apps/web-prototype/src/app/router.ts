import { useEffect, useState } from "react";

export type RouteName =
  | "today"
  | "learn"
  | "progress"
  | "about"
  | "setup"
  | "subject"
  | "lesson"
  | "practice"
  | "summary"
  | "not-found";

export interface Route {
  name: RouteName;
  param?: string;
}

export function parseRoute(hash: string): Route {
  const path = hash.replace(/^#/, "").replace(/\/+$/, "") || "/";
  const parts = path.split("/").filter(Boolean);

  if (parts.length === 0) return { name: "today" };
  if (parts[0] === "learn" && parts.length === 1) return { name: "learn" };
  if (parts[0] === "progress" && parts.length === 1) return { name: "progress" };
  if (parts[0] === "about" && parts.length === 1) return { name: "about" };
  if (parts[0] === "setup" && parts.length === 1) return { name: "setup" };
  if (parts[0] === "summary" && parts.length === 1) return { name: "summary" };
  if (parts[0] === "subject" && parts[1]) {
    return { name: "subject", param: decodeURIComponent(parts[1]) };
  }
  if (parts[0] === "lesson" && parts[1]) {
    return { name: "lesson", param: decodeURIComponent(parts[1]) };
  }
  if (parts[0] === "practice" && parts[1]) {
    return { name: "practice", param: decodeURIComponent(parts[1]) };
  }
  return { name: "not-found" };
}

export function useRoute(): Route {
  const [route, setRoute] = useState<Route>(() =>
    parseRoute(window.location.hash),
  );

  useEffect(() => {
    const onHashChange = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  return route;
}

export function navigate(path: string): void {
  const next = path.startsWith("/") ? path : `/${path}`;
  if (window.location.hash === `#${next}`) return;
  window.location.hash = next;
}

export function pathFor(
  name: Exclude<RouteName, "not-found">,
  param?: string,
): string {
  if (name === "today") return "/";
  return param ? `/${name}/${encodeURIComponent(param)}` : `/${name}`;
}
