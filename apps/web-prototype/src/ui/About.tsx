import { BackLink } from "./bits.tsx";

export function About() {
  return (
    <div className="page page--narrow about-page">
      <BackLink href="#/">Today</BackLink>

      <header className="page-head page-head--subject">
        <p className="eyebrow">Development context</p>
        <h1 className="display">About this prototype</h1>
        <p className="lede">
          Quira is a design experiment for a calm study companion.
        </p>
      </header>

      <div className="about-copy">
        <section aria-labelledby="about-what">
          <h2 id="about-what">What this is</h2>
          <p>
            This prototype tests one connected journey: read a lesson, answer
            questions, get feedback, review a session, and return to a saved
            place. It is not the production mobile app.
          </p>
        </section>

        <section aria-labelledby="about-content">
          <h2 id="about-content">Content</h2>
          <p>
            The lessons and questions are original sample content. They are not
            past questions, and they do not represent the full JAMB or WAEC
            syllabus.
          </p>
        </section>

        <section aria-labelledby="about-progress">
          <h2 id="about-progress">Progress</h2>
          <p>
            Progress is stored only in this browser on this device. It is not
            synced to an account, and clearing site data removes it.
          </p>
        </section>

        <section aria-labelledby="about-production">
          <h2 id="about-production">Production direction</h2>
          <p>
            The production app is planned as a separate Flutter client with a
            Rust backend and PostgreSQL. Offline study, SQLite caching and
            synchronization are design requirements, not implemented here.
          </p>
        </section>
      </div>
    </div>
  );
}
