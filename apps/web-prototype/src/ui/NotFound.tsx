export function NotFound() {
  return (
    <div className="page page--narrow empty-state">
      <p className="eyebrow">Not here</p>
      <h1 className="display">This page has moved on.</h1>
      <p className="lede">
        The link may be old, or the topic may not be part of this sample.
      </p>
      <a className="btn btn--primary" href="#/">
        Back to Today
      </a>
    </div>
  );
}
