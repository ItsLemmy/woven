import { PLATFORMS, STAND_IN, type Platform, downloadUrl } from "../downloads";

export function DownloadLink({ className, platform }: { className: string; platform?: Platform }) {
  const one = platform ?? PLATFORMS[0];
  return (
    <a className={className} href={downloadUrl(one)} data-get={platform?.id ?? ""}>
      {`Download for ${one.name}`}
    </a>
  );
}

export function StandInNote() {
  return STAND_IN ? (
    <p className="note">
      woven’s first build isn’t out yet. Until it is, the latest download is{" "}
      <a href={STAND_IN.url}>{STAND_IN.name}</a>, woven’s earlier release.
    </p>
  ) : null;
}
