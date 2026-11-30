import { createFileRoute } from "@tanstack/react-router";
import {
  CLIPS,
  type Change,
  KINDS,
  RELEASES,
  type Release,
  anchor,
  published,
  titled,
  within,
} from "../changelog";
import { Shell } from "../components/shell";
import { Side } from "../components/side";
import { PLATFORMS, SOURCE } from "../downloads";
import { FEED, pageHead } from "../seo";

export const Route = createFileRoute("/changelog")({
  head: () =>
    pageHead({
      path: "/changelog",
      title: "Changelog · woven",
      description:
        "What changed in each version of woven, a free, open-source browser, with a short clip of what's new.",
    }),
  component: Changelog,
});

const name = (id: string) => PLATFORMS.find((platform) => platform.id === id)?.name ?? id;

const short = (date: string) => {
  const [day, month] = date.split(" ");
  return `${day} ${month?.slice(0, 3)}`;
};

function Listed({ change }: { change: Change }) {
  return (
    <li data-os={change.only?.join(" ")} data-area={change.area}>
      <b>{change.area}</b> {change.text}
      {change.only && (
        <>
          {" "}
          <span className="os">{change.only.map(name).join(", ")}</span>
        </>
      )}
    </li>
  );
}

function ReleasePanel({ release }: { release: Release }) {
  const shown = release.changes.filter((change) => change.clip);
  const listed = release.changes.filter((change) => !change.clip);
  const of = (kind: Change["kind"]) => listed.filter((change) => change.kind === kind);
  const label = (kind: Change["kind"]) => KINDS.find((one) => one.kind === kind)!.label;
  const heading = (kind: Change["kind"]) => (
    <h3>
      {label(kind)} <span>{of(kind).length}</span>
    </h3>
  );
  const items = (kind: Change["kind"]) =>
    of(kind).map((change) => <Listed key={change.text} change={change} />);
  return (
    <article className="panel release" id={anchor(release)}>
      <header>
        <h2>
          <a href={`#${anchor(release)}`}>{titled(release)}</a>
        </h2>
        <time>{release.date}</time>
        {release.urgent && <span className="tag">Security update</span>}
      </header>
      <p className="sum">{release.summary}</p>
      {shown.length > 0 && (
        <div className={shown.length > 1 ? "clips pair" : "clips"}>
          {shown.map((change) => (
            <figure key={change.clip}>
              <div className="clip">
                <video
                  muted
                  loop
                  playsInline
                  preload="none"
                  width={1280}
                  height={720}
                  poster={`${CLIPS}/${change.clip}.webp`}
                  data-still={`${CLIPS}/${change.clip}-still.webp`}
                  aria-label={change.text}
                >
                  <source src={`${CLIPS}/${change.clip}.mp4`} type="video/mp4" />
                </video>
                <button
                  type="button"
                  className="enlarge"
                  aria-label={`Enlarge the clip: ${change.area}`}
                >
                  <svg viewBox="0 0 16 16" aria-hidden>
                    <path
                      d="M9.5 2.5h4v4M6.5 13.5h-4v-4M13.5 2.5L9 7M2.5 13.5L7 9"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="1.8"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                    />
                  </svg>
                </button>
              </div>
              <figcaption>
                <b>{change.area}</b>
                {change.text}
              </figcaption>
            </figure>
          ))}
        </div>
      )}
      {of("security").length > 0 && (
        <div className="kind security">
          {heading("security")}
          <ul>{items("security")}</ul>
        </div>
      )}
      {of("new").length > 0 && (
        <div className="kind new">
          {heading("new")}
          <ul>{items("new")}</ul>
        </div>
      )}
      {(["changed", "fixed"] as const).map(
        (kind) =>
          of(kind).length > 0 && (
            <details key={kind} className={`kind ${kind}`}>
              <summary>
                {heading(kind)}
                <span className="in">
                  {within([...new Set(of(kind).map((change) => change.area))])}
                </span>
              </summary>
              <ul>{items(kind)}</ul>
            </details>
          ),
      )}
    </article>
  );
}

const Entry = ({ release }: { release: Release }) => (
  <a href={`#${anchor(release)}`}>
    <b>{release.version}</b>
    <span>{short(release.date ?? "")}</span>
  </a>
);

function Changelog() {
  const releases = published(
    RELEASES,
    import.meta.env.WOVEN_PUBLISHED ?? import.meta.env.ILO_PUBLISHED,
  );
  const woven = releases.filter((release) => !release.name);
  const ilo = releases.filter((release) => release.name === "ilo");
  return (
    <Shell
      here="/changelog"
      after={
        <dialog className="view" aria-label="Clip">
          <button type="button" className="shut" aria-label="Close">
            <svg viewBox="0 0 14 14" aria-hidden>
              <path
                d="M2 2l10 10M12 2L2 12"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
              />
            </svg>
          </button>
          <div className="stage" />
          <p />
        </dialog>
      }
    >
      <div className="top">
        <div>
          <h1>Changelog</h1>
          <p className="lede">
            What changed in each version of woven. Releases before the rename came out as ilo and
            are listed below under that name. Also in{" "}
            <a href={`${SOURCE}/releases`}>GitHub releases</a> and as <a href={FEED}>a feed</a>.
          </p>
        </div>
      </div>
      <div className="cols">
        <Side label="Versions">
          {woven.map((release) => (
            <Entry key={anchor(release)} release={release} />
          ))}
          {ilo.length > 0 && <p className="side-label">As ilo</p>}
          {ilo.map((release) => (
            <Entry key={anchor(release)} release={release} />
          ))}
        </Side>
        <div>
          <div className="filter" role="group" aria-label="Platform">
            <span>Changes for</span>
            <button type="button" aria-pressed="true" data-os="">
              All
            </button>
            {PLATFORMS.map((platform) => (
              <button key={platform.id} type="button" aria-pressed="false" data-os={platform.id}>
                {platform.name}
              </button>
            ))}
          </div>
          {woven.map((release) => (
            <ReleasePanel key={anchor(release)} release={release} />
          ))}
          {ilo.length > 0 && (
            <section className="era" aria-labelledby="era-ilo">
              <header>
                <h2 id="era-ilo">ilo</h2>
                <p>
                  These releases came out when woven was called ilo, and their version numbers are
                  ilo’s.
                </p>
              </header>
              {ilo.map((release) => (
                <ReleasePanel key={anchor(release)} release={release} />
              ))}
            </section>
          )}
        </div>
      </div>
    </Shell>
  );
}
