import type { ReactNode } from "react";
import { FAQ } from "../faq";
import { DownloadLink, StandInNote } from "./download";
import { type Here, Shell } from "./shell";

export type Feature = {
  say: ReactNode;
  body: ReactNode;
  art?: Shot & {
    after?: Shot & { key: string };
  };
};

type Shot = { src: string; alt: string };

export function Picture({ art, at = 0 }: { art: NonNullable<Feature["art"]>; at?: number }) {
  const shot = ({ src, alt }: Shot, className?: string) => (
    <img
      className={className}
      src={src}
      alt={alt}
      width={1280}
      height={800}
      loading="lazy"
      decoding="async"
    />
  );
  if (!art.after) return <div className="art shot">{shot(art)}</div>;
  const id = `press-${at}`;
  return (
    <>
      <input className="press" type="checkbox" id={id} aria-label={`Press ${art.after.key}`} />
      <label className="art shot pressed" htmlFor={id}>
        {shot(art, "before")}
        {shot(art.after, "after")}
      </label>
    </>
  );
}

export function FeaturePage({
  here,
  label,
  title,
  lede,
  sections,
  asked,
}: {
  here?: Here;
  label: string;
  title: string;
  lede: ReactNode;
  sections: Feature[];
  asked: string[];
}) {
  const questions = asked.map((question) => FAQ.find((entry) => entry.question === question)!);
  const rows: Feature[][] = [];
  for (const section of sections) {
    const last = rows.at(-1);
    if (!section.art && last && !last[0]!.art && last.length < 2) last.push(section);
    else rows.push([section]);
  }
  return (
    <Shell here={here} name="feature">
      <div className="top">
        <p className="label">{label}</p>
        <h1>{title}</h1>
        <p className="lede">{lede}</p>
        <DownloadLink className="button" />
        <StandInNote />
      </div>

      {rows.map((row, index) =>
        row[0]!.art ? (
          <section key={index} className="feat">
            <div>
              <h2 className="say">{row[0]!.say}</h2>
              {row[0]!.body}
            </div>
            <div>
              <Picture art={row[0]!.art} at={index} />
            </div>
          </section>
        ) : (
          <div key={index} className="feat pair">
            {row.map(({ say, body }, at) => (
              <section key={at}>
                <h2 className="say">{say}</h2>
                {body}
              </section>
            ))}
          </div>
        ),
      )}

      <section className="asked" aria-labelledby="asked-label">
        <div>
          <h2 className="label" id="asked-label">
            Questions
          </h2>
          <a className="more" href="/help">
            More in Help <span aria-hidden>→</span>
          </a>
        </div>
        <div className="asked-list">
          {questions.map(({ question, answer }) => (
            <details key={question}>
              <summary>{question}</summary>
              <p>{answer}</p>
            </details>
          ))}
        </div>
      </section>
    </Shell>
  );
}
