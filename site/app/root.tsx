import {
  isRouteErrorResponse,
  Links,
  Meta,
  NavLink,
  Outlet,
  Scripts,
  ScrollRestoration,
  useLocation,
} from "react-router";
import { Chip, Link } from "@workers-comp/ui";

import "@fontsource/crimson-pro/400.css";
import "@fontsource/crimson-pro/600.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";
import "@fontsource/fira-code/400.css";
import "@workers-comp/ui/styles.css";
import "./app.css";

import type { Route } from "./+types/root";

const pages = [
  { to: "/", label: "The harness" },
  { to: "/optimization", label: "The optimization" },
  { to: "/round-2", label: "Round 2: Wasmtime" },
  { to: "/round-3", label: "Round 3: one machine" },
];

export function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <head>
        <meta charSet="utf-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <meta name="color-scheme" content="light dark" />
        <Meta />
        <Links />
      </head>
      <body>
        {children}
        <ScrollRestoration />
        <Scripts />
      </body>
    </html>
  );
}

export default function App() {
  const { pathname } = useLocation();
  return (
    <div className="shell">
      <header className="masthead">
        <p className="kicker">Advent of Code 2026 · wasm leaderboard</p>
        <p className="site-title">One lead, five helpers, a git board</p>
        <nav aria-label="Pages" className="nav">
          {pages.map((p) => (
            <Chip key={p.to} as={NavLink} to={p.to} end current={pathname === p.to}>
              {p.label}
            </Chip>
          ))}
        </nav>
      </header>
      <main>
        <Outlet />
      </main>
      <footer className="footer">
        <p>
          Code and board history:{" "}
          <Link external href="https://github.com/johnpangalos/aoc-2026/pull/4">
            PR #4
          </Link>{" "}
          · board branch <code>claude/opt-board</code>
        </p>
      </footer>
    </div>
  );
}

export function ErrorBoundary({ error }: Route.ErrorBoundaryProps) {
  let message = "Error";
  let details = "Something went wrong.";
  if (isRouteErrorResponse(error)) {
    message = error.status === 404 ? "404" : "Error";
    details = error.status === 404 ? "No page here." : error.statusText || details;
  } else if (import.meta.env.DEV && error instanceof Error) {
    details = error.message;
  }
  return (
    <main className="shell">
      <h1>{message}</h1>
      <p>{details}</p>
    </main>
  );
}
