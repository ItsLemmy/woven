import type { ReactNode } from "react";
import { SOURCE, X } from "../downloads";
import { PAGE } from "../page";
import { POSTS } from "../posts";
import { DownloadLink, StandInNote } from "./download";
import { GitHubMark } from "./github-mark";
import { Knot } from "./knot";
import { PEAKS } from "./peaks";

export type Here = "/threads" | "/changelog" | "/help" | "/blog";

export function Shell({
  here,
  name,
  fine,
  after,
  children,
}: {
  here?: Here;
  name?: string;
  fine?: ReactNode;
  after?: ReactNode;
  children: ReactNode;
}) {
  const current = (path: Here) => (here === path ? "page" : undefined);
  return (
    <>
      <a className="skip" href="#content">
        Skip to content
      </a>
      <div className="sheet">
        <header className="nav">
          <a className="brand" href="/" aria-label="woven, home">
            <Knot id="knot-nav" className="brand-knot" />
            <span translate="no">woven</span>
          </a>
          <nav className="nav-links" aria-label="Site">
            <a href="/threads" aria-current={current("/threads")}>
              Threads
            </a>
            <a href={SOURCE}>Open source</a>
            <a href="/changelog" aria-current={current("/changelog")}>
              Changelog
            </a>
            <DownloadLink className="button small" />
          </nav>
        </header>
        <main className={name} id="content">
          {children}
        </main>
        <footer className="foot">
          <section className="end" aria-labelledby="end-say">
            <pre className="end-art" aria-hidden>
              {PEAKS}
            </pre>
            <Knot id="knot-close" className="close-knot" drawn />
            <h2 id="end-say">
              Pick up a thread.
              <br />
              <span>Your assistant takes it from here.</span>
            </h2>
            <DownloadLink className="button" />
            <StandInNote />
          </section>
          <div className="foot-main">
            <div className="foot-name">
              <a className="brand" href="/" aria-label="woven, home">
                <Knot id="knot-foot" className="brand-knot" />
                <span translate="no">woven</span>
              </a>
              <p>
                Free software: woven’s own code is GPL-3.0. This site sets no cookies and runs no
                trackers.
              </p>
              {fine && <p>{fine}</p>}
            </div>
            <nav className="foot-cols" aria-label="More">
              <div>
                <h2>Download</h2>
                <a href="/mac">Mac</a>
                <a href="/windows">Windows</a>
                <a href="/linux">Linux</a>
              </div>
              <div>
                <h2>Features</h2>
                <a href="/threads">Threads</a>
                <a href="/spaces">Spaces</a>
                <a href="/mcp">MCP server</a>
              </div>
              <div>
                <h2>Read</h2>
                <a href="/changelog">Changelog</a>
                {POSTS.length > 0 && <a href="/blog">Blog</a>}
                <a href="/help">Help</a>
                <a href="/privacy">Privacy</a>
                <a href="/terms">Terms</a>
              </div>
              <div>
                <h2>Source</h2>
                <a href={SOURCE}>Code</a>
                <a href={`${SOURCE}/blob/main/LICENSE`}>GPL-3.0</a>
              </div>
            </nav>
          </div>
          <div className="foot-base">
            <p>© 2026 the woven contributors</p>
            <p className="foot-icons">
              <a href="/changelog.xml" aria-label="Changelog feed">
                <svg viewBox="0 0 16 16" aria-hidden>
                  <circle cx="3.5" cy="12.5" r="1.5" />
                  <path d="M2 7.5a6.5 6.5 0 0 1 6.5 6.5M2 3a11 11 0 0 1 11 11" />
                </svg>
              </a>
              <a href={SOURCE} aria-label="woven on GitHub">
                <GitHubMark />
              </a>
              <a href={X} aria-label="woven on X">
                <svg className="mark" viewBox="0 0 24 24" aria-hidden>
                  <path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z" />
                </svg>
              </a>
            </p>
          </div>
        </footer>
      </div>
      {after}
      <script dangerouslySetInnerHTML={{ __html: PAGE }} />
    </>
  );
}
