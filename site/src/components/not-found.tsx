import { Knot } from "./knot";
import { Shell } from "./shell";

export function NotFound() {
  return (
    <>
      <title>Nothing here · woven</title>
      <meta name="robots" content="noindex" />
      <Shell name="lost">
        <div className="top">
          <Knot id="knot-lost" className="lost-knot" sign />
          <h1>Lost the thread.</h1>
          <p className="lede">
            There’s no page at this address. Try <a href="/">the home page</a>,{" "}
            <a href="/help">Help</a> or the <a href="/changelog">changelog</a>.
          </p>
        </div>
      </Shell>
    </>
  );
}
