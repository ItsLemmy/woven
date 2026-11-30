import type { ReactNode } from "react";
import { RELEASES, published, titled } from "../changelog";
import { PLATFORMS, type Platform, STAGE } from "../downloads";
import { DownloadLink, StandInNote } from "./download";
import { Shell } from "./shell";

type Id = Platform["id"];

const COPY: Record<
  Id,
  { install: ReactNode; differs: ReactNode; window?: { src: string; alt: string } }
> = {
  mac: {
    window: {
      src: "/media/woven/browsing.webp",
      alt: "woven on a Mac: a Space with its pinned tabs, today’s tabs and the Spaces along the sidebar’s foot.",
    },
    install: <p>Open the download and drag woven into Applications.</p>,
    differs: (
      <p>
        Netflix and other protected video play in macOS's own web engine, so woven downloads nothing
        for them.
      </p>
    ),
  },
  windows: {
    install: (
      <p>
        Run the installer, which installs woven for you alone and asks for no administrator. It
        isn't signed yet, so Windows may say it protected your PC: choose More info, then Run
        anyway.
      </p>
    ),
    differs: (
      <p>
        Netflix and other protected video play with Windows' own PlayReady, so woven downloads
        nothing for them.
      </p>
    ),
  },
  linux: {
    install: (
      <>
        <p>
          woven is a Flatpak. Open the download with your software centre, or run{" "}
          <code>flatpak install --user woven-linux-x86_64.flatpak</code> where you saved it. Flatpak
          fetches the runtime woven runs on from Flathub if you don't have it.
        </p>
        <p>woven runs natively on Wayland.</p>
      </>
    ),
    differs: (
      <p>
        Netflix and other protected video need Google's Widevine module, which woven doesn't ship.
        Once you allow protected video, woven downloads it for you, and Settings removes it again.
      </p>
    ),
  },
};

const platform = (id: Id) => PLATFORMS.find((one) => one.id === id)!;

export function PlatformPage({ id }: { id: Id }) {
  const one = platform(id);
  const copy = COPY[id];
  const newest = published(
    RELEASES,
    import.meta.env.WOVEN_PUBLISHED ?? import.meta.env.ILO_PUBLISHED,
  )[0];
  const updates =
    id === "linux"
      ? "Flatpak updates woven with your other Flatpak apps."
      : "woven updates itself. To look now, choose Check for Updates… in the woven menu, or type “update” in the command bar.";
  return (
    <Shell name="platform">
      <div className="top">
        <h1>woven for {one.name}</h1>
        <p className="lede">
          A free, open-source browser, {STAGE} for {one.name}: Spaces for everything you have open,
          and threads where your own assistant works in tabs of its own while you keep browsing.
          Built on Chromium, so your sites and Chrome’s extensions work.
        </p>
        <DownloadLink className="button" platform={one} />
        <StandInNote />
        {newest && (
          <p className="note">
            <a href="/changelog">
              Version {titled(newest)}, {newest.date}
            </a>
          </p>
        )}
      </div>
      {copy.window && (
        <figure className="field crop" style={{ backgroundImage: "url(/media/woven/valley.webp)" }}>
          <img
            className="window"
            src={copy.window.src}
            alt={copy.window.alt}
            width={2480}
            height={1560}
            loading="lazy"
          />
        </figure>
      )}
      <div className="cols alone">
        <dl className="text rows">
          <div>
            <dt>Needs</dt>
            <dd>{one.needs}.</dd>
          </div>
          <div>
            <dt>Installing</dt>
            <dd>
              {copy.install}
              <p>
                To bring your tabs, bookmarks and history from another browser, choose Import from
                Other Browsers… in the woven menu, or type “import” in the command bar.
              </p>
            </dd>
          </div>
          <div>
            <dt>Threads</dt>
            <dd>
              Threads run on Claude or ChatGPT, with the account you already have: woven runs the
              Claude Code or Codex app on your computer, signed in as you.
            </dd>
          </div>
          <div>
            <dt>Updates</dt>
            <dd>
              {updates} What changed is in the <a href="/changelog">changelog</a>.
            </dd>
          </div>
          <div>
            <dt>Privacy</dt>
            <dd>
              <p>
                woven blocks ads and trackers with uBlock Origin, built in, and needs no account. It
                sends one anonymous count a day only if you turn that on, and crash reports only if
                you say so. <a href="/privacy">Privacy</a> lists every service it talks to.
              </p>
              {copy.differs}
            </dd>
          </div>
          <div>
            <dt>Learning woven</dt>
            <dd>
              <a href="/help">Help</a> is the short version of how woven works: Spaces, tabs, the
              command bar, threads and what they may do.
            </dd>
          </div>
        </dl>
      </div>
    </Shell>
  );
}
