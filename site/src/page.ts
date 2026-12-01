import { PLATFORMS, cantRun, downloadUrl, platformIdFor, runsWoven } from "./downloads";
import { field } from "./field";
import { SEND, SEND_LABEL, type Sent, mailFor } from "./send";

type Downloads = Record<string, { name: string; url: string }>;

export function page(
  runs: (agent: string, touches: number) => boolean,
  idFor: (agent: string) => string | undefined,
  cantRun: (
    id: string,
    hints: { platformVersion?: string; architecture?: string; bitness?: string },
  ) => string | undefined,
  mail: (sent: Sent) => string,
  alive: (card: HTMLElement, art: HTMLElement) => void,
  downloads: Downloads,
  send: { label: typeof SEND_LABEL; sent: Sent },
) {
  const here = runs(navigator.userAgent, navigator.maxTouchPoints);
  const id = idFor(navigator.userAgent) ?? "";
  const mine = downloads[id];
  const address = document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href;
  for (const link of document.querySelectorAll<HTMLAnchorElement>("a[data-get]")) {
    const own = !link.dataset.get;
    if (here) {
      if (own && mine) {
        link.href = mine.url;
        link.textContent = `Download for ${mine.name}`;
      }
      continue;
    }
    const sent = { ...send.sent, url: (!own && address) || send.sent.url };
    link.href = mail(sent);
    link.textContent = own ? send.label.brief : send.label.full;
    link.addEventListener("click", (event) => {
      if (!("share" in navigator)) return;
      event.preventDefault();
      navigator.share(sent).catch(() => {});
    });
  }

  const agent = (
    navigator as Navigator & {
      userAgentData?: { getHighEntropyValues(hints: string[]): Promise<Record<string, string>> };
    }
  ).userAgentData;
  if (here && mine && agent)
    agent
      .getHighEntropyValues(["platformVersion", "architecture", "bitness"])
      .then((hints) => {
        const why = cantRun(id, hints);
        if (!why) return;
        for (const link of document.querySelectorAll<HTMLAnchorElement>("a[data-get]")) {
          if (link.dataset.get && link.dataset.get !== id) continue;
          link.removeAttribute("href");
          link.setAttribute("aria-disabled", "true");
          link.classList.add("off");
          link.textContent = why;
        }
      })
      .catch(() => {});

  const home = document.querySelector<HTMLAnchorElement>(".sheet:has(.home) .brand");
  home?.addEventListener("click", (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button) return;
    event.preventDefault();
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    window.scrollTo({ top: 0, behavior: still ? "auto" : "smooth" });
    if (location.hash) history.replaceState(null, "", location.pathname + location.search);
  });

  const repo = document.querySelector<HTMLAnchorElement>("a:has(> .repo)");
  if (repo && "IntersectionObserver" in window) {
    const near = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        near.disconnect();
        fetch("/github.json")
          .then((answer) => (answer.ok ? answer.json() : undefined))
          .then((now?: { stars: unknown; contributors: unknown; faces: unknown }) => {
            const { stars, contributors, faces } = now ?? {};
            if (!Number.isInteger(stars) || !Number.isInteger(contributors)) return;
            if (!Array.isArray(faces) || !faces.every((one) => typeof one === "string")) return;
            const many = (n: number, one: string) =>
              `${n.toLocaleString("en")} ${n === 1 ? one : `${one}s`}`;
            const [starCount, people] = [stars as number, contributors as number];
            const number = document.createElement("b");
            number.textContent = starCount.toLocaleString("en");
            repo
              .querySelector(".repo-stars")
              ?.replaceChildren(number, ` ${starCount === 1 ? "star" : "stars"}`);
            const drawn = repo.querySelector(".faces");
            const had = new Map(
              [...(drawn?.children ?? [])].map((one) => [(one as HTMLElement).dataset.login, one]),
            );
            drawn?.replaceChildren(
              ...(faces as string[]).map((login) => {
                const old = had.get(login);
                if (old?.tagName === "IMG") return old;
                const face = document.createElement("img");
                Object.assign(face, { alt: "", width: 64, height: 64, decoding: "async" });
                face.dataset.login = login;
                face.src = `/github/faces/${encodeURIComponent(login)}`;
                return face;
              }),
            );
            const count = repo.querySelector(".repo-count");
            if (count) count.textContent = many(people, "contributor");
            repo.setAttribute(
              "aria-label",
              `woven on GitHub: ${many(starCount, "star")}, ${many(people, "contributor")}`,
            );
          })
          .catch(() => {});
      },
      { rootMargin: "100% 0px" },
    );
    near.observe(repo);
  }

  const knot = document.querySelector<SVGElement>(".close-knot");
  if (
    knot &&
    "IntersectionObserver" in window &&
    !matchMedia("(prefers-reduced-motion: reduce)").matches
  ) {
    knot.classList.add("ready");
    const sight = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        knot.classList.add("in");
        sight.disconnect();
      },
      { threshold: 1 },
    );
    sight.observe(knot);
  }

  const tiles = document.querySelector<HTMLElement>(".tiles");
  const turns = [...document.querySelectorAll<HTMLElement>(".tiles [data-turn]")].sort(
    (a, b) => Number(a.dataset.turn) - Number(b.dataset.turn),
  );
  if (tiles && turns.length > 2) {
    const width = document.documentElement.clientWidth;
    const ask = (tile: HTMLElement) => tile.querySelector("i")!.getBoundingClientRect();
    const fits = (tile: HTMLElement, beside?: HTMLElement) => {
      const box = ask(tile);
      if (box.left < 8 || box.right > width - 8) return false;
      if (!beside) return true;
      const other = ask(beside);
      return (
        box.right + 8 < other.left ||
        other.right + 8 < box.left ||
        box.bottom + 8 < other.top ||
        other.bottom + 8 < box.top
      );
    };
    const shown: HTMLElement[] = [];
    let at = -1;
    const next = () => {
      for (let step = 1; step <= turns.length; step++) {
        const tile = turns[(at + step) % turns.length]!;
        if (shown.includes(tile) || !fits(tile, shown.at(-1))) continue;
        at = turns.indexOf(tile);
        return tile;
      }
    };
    for (const tile of turns) tile.classList.remove("shown");
    while (shown.length < 2) {
      const tile = next();
      if (!tile) break;
      shown.push(tile);
    }
    for (const tile of shown) tile.classList.add("shown");

    if (
      "IntersectionObserver" in window &&
      !matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      let timer = 0;
      let seen = false;
      const plan = () => {
        clearTimeout(timer);
        if (seen && !tiles.matches(":hover") && !document.hidden)
          timer = window.setTimeout(turn, 1700);
      };
      const turn = () => {
        const old = shown.shift();
        old?.classList.remove("shown");
        const tile = next();
        if (tile) {
          shown.push(tile);
          tile.classList.add("shown");
        } else if (old) {
          shown.unshift(old);
          old.classList.add("shown");
        }
        plan();
      };
      new IntersectionObserver(([entry]) => {
        seen = !!entry?.isIntersecting;
        plan();
      }).observe(tiles);
      tiles.addEventListener("pointerleave", plan);
      tiles.addEventListener("pointerenter", () => clearTimeout(timer));
      document.addEventListener("visibilitychange", plan);
    }
  }

  const card = document.querySelector<HTMLElement>(".end");
  const art = card?.querySelector<HTMLElement>(".end-art");
  if (card && art) alive(card, art);

  const marks = new Map<Element, HTMLAnchorElement>();
  for (const link of document.querySelectorAll<HTMLAnchorElement>(".side a")) {
    const part = document.getElementById(decodeURIComponent(link.hash.slice(1)));
    if (part) marks.set(part, link);
  }
  if (marks.size && "IntersectionObserver" in window) {
    const seen = new Set<Element>();
    const watch = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) seen.add(entry.target);
          else seen.delete(entry.target);
        }
        let read: HTMLAnchorElement | undefined;
        for (const [part, link] of marks) read ??= seen.has(part) ? link : undefined;
        for (const link of marks.values()) link.classList.toggle("here", link === read);
        const list = read?.parentElement;
        if (read && list) {
          const under = read.offsetTop + read.offsetHeight - list.clientHeight;
          if (read.offsetTop < list.scrollTop) list.scrollTop = read.offsetTop - 12;
          else if (under > list.scrollTop) list.scrollTop = under + 12;
        }
      },
      { rootMargin: "-96px 0px -55% 0px" },
    );
    for (const part of marks.keys()) watch.observe(part);
  }

  const releases = [...document.querySelectorAll<HTMLElement>(".release")];
  const unfold = () => {
    const id = decodeURIComponent(location.hash.slice(1));
    if (id && !document.getElementById(id) && document.getElementById(`ilo-${id}`)) {
      location.replace(`#ilo-${id}`);
      return;
    }
    const release = document.getElementById(id);
    if (!release?.classList.contains("release")) return;
    for (const fold of release.querySelectorAll("details")) fold.open = true;
  };
  if (releases.length) {
    addEventListener("hashchange", unfold);
    unfold();
  }

  const within = (areas: string[]) =>
    areas.length > 3
      ? `in ${areas.slice(0, 3).join(", ")} and ${areas.length - 3} more`
      : `in ${areas.length > 1 ? `${areas.slice(0, -1).join(", ")} and ${areas.at(-1)}` : (areas[0] ?? "")}`;
  const picks = [...document.querySelectorAll<HTMLButtonElement>(".filter button")];
  for (const pick of picks) {
    pick.addEventListener("click", () => {
      const os = pick.dataset.os ?? "";
      for (const each of picks) each.setAttribute("aria-pressed", String(each === pick));
      for (const kind of document.querySelectorAll<HTMLElement>(".release .kind")) {
        const areas: string[] = [];
        for (const change of kind.querySelectorAll<HTMLElement>("li")) {
          const only = change.dataset.os;
          change.hidden = !!os && !!only && !only.split(" ").includes(os);
          const area = change.dataset.area;
          if (!change.hidden && area && !areas.includes(area)) areas.push(area);
        }
        const left = [...kind.querySelectorAll("li")].filter((change) => !change.hidden).length;
        kind.hidden = !left;
        const count = kind.querySelector("h3 span");
        if (count) count.textContent = String(left);
        const where = kind.querySelector(".in");
        if (where) where.textContent = within(areas);
      }
    });
  }

  const view = document.querySelector<HTMLDialogElement>("dialog.view");
  const stage = view?.querySelector<HTMLElement>(".stage");
  const words = view?.querySelector<HTMLElement>("p");
  if (view && stage && words) {
    const reduce = matchMedia("(prefers-reduced-motion: reduce)");
    const narrow = matchMedia("(max-width: 900px)");
    const stand = (figure: HTMLElement) => {
      const from = figure.querySelector("video");
      if (!from) return;
      if (narrow.matches) {
        const phone = from as HTMLVideoElement & { webkitEnterFullscreen?: () => void };
        if (phone.requestFullscreen) {
          const had = from.controls;
          from.controls = true;
          const back = () => {
            if (document.fullscreenElement === from) return;
            from.controls = had;
            from.removeEventListener("fullscreenchange", back);
          };
          from.addEventListener("fullscreenchange", back);
          phone.requestFullscreen().catch(back);
        } else phone.webkitEnterFullscreen?.();
        return;
      }
      const video = document.createElement("video");
      video.muted = true;
      video.loop = true;
      video.playsInline = true;
      video.poster = from.poster;
      video.src = from.currentSrc || from.querySelector("source")?.src || "";
      video.setAttribute("aria-label", from.getAttribute("aria-label") ?? "");
      if (reduce.matches) video.controls = true;
      else {
        video.autoplay = true;
        video.currentTime = from.currentTime;
      }
      stage.replaceChildren(video);
      words.innerHTML = figure.querySelector("figcaption")?.innerHTML ?? "";
      view.showModal();
    };
    for (const figure of document.querySelectorAll<HTMLElement>(".clips figure")) {
      figure.querySelector(".enlarge")?.addEventListener("click", () => stand(figure));
      figure.querySelector("video")?.addEventListener("click", (event) => {
        if (!(event.currentTarget as HTMLVideoElement).controls) stand(figure);
      });
    }
    view.addEventListener("click", (event) => {
      const on = event.target as HTMLElement;
      const clip = on instanceof HTMLVideoElement && !on.controls;
      if (on === view || on.closest(".shut") || clip) view.close();
    });
    view.addEventListener("close", () => {
      const video = stage.querySelector("video");
      if (video) {
        video.pause();
        video.removeAttribute("src");
        video.load();
      }
      stage.replaceChildren();
    });
  }
}

const DOWNLOADS: Downloads = Object.fromEntries(
  PLATFORMS.map((platform) => [platform.id, { name: platform.name, url: downloadUrl(platform) }]),
);

const data = (value: unknown) => JSON.stringify(value).replace(/</g, "\\u003c");

export const PAGE = `(${String(page)})(${[runsWoven, platformIdFor, cantRun, mailFor, field].map(String).join(",")},${data(DOWNLOADS)},${data({ label: SEND_LABEL, sent: SEND })})`;
