import { findSubject } from "../content/fixtures.ts";
import { topicStats, type ProgressState } from "../domain/progress.ts";
import { BackLink, plural } from "./bits.tsx";
import { IconArrow } from "./icons.tsx";
import { NotFound } from "./NotFound.tsx";

interface SubjectPageProps {
  subjectId: string;
  state: ProgressState;
  onStartPractice: (topicId: string) => void;
}

export function SubjectPage({
  subjectId,
  state,
  onStartPractice,
}: SubjectPageProps) {
  const subject = findSubject(subjectId);
  if (!subject) return <NotFound />;

  return (
    <div className="page page--narrow">
      <BackLink href="#/learn">All subjects</BackLink>

      <header className="page-head page-head--subject">
        <p className="eyebrow">{subject.area}</p>
        <h1 className="display">{subject.name}</h1>
        <p className="lede">{subject.description}</p>
      </header>

      <section aria-labelledby="topics-title">
        <div className="section-head">
          <h2 id="topics-title">Topics</h2>
        </div>

        <div className="topic-stack">
          {subject.topics.map((topic) => {
            const stats = topicStats(state, topic.id);
            const completed = state.completedLessons.includes(topic.id);
            const status =
              stats.attempts > 0
                ? "Practised"
                : completed
                  ? "Lesson read"
                  : "Not started";

            return (
              <article className="topic-card" key={topic.id}>
                <div className="topic-card__top">
                  <span className="label">{topic.level}</span>
                  <span
                    className={`chip ${
                      status === "Not started" ? "chip--quiet" : ""
                    }`}
                  >
                    {status}
                  </span>
                </div>

                <h3 className="topic-card__title">{topic.title}</h3>
                <p className="topic-card__summary">{topic.summary}</p>

                <ul className="meta-row">
                  <li>{topic.minutes}-minute lesson</li>
                  <li>{plural(topic.questions.length, "question")}</li>
                </ul>

                <div className="topic-card__actions">
                  {completed ? (
                    <>
                      <button
                        type="button"
                        className="btn btn--primary"
                        onClick={() => onStartPractice(topic.id)}
                      >
                        Practise {plural(topic.questions.length, "question")}
                        <IconArrow width={18} height={18} />
                      </button>
                      <a
                        className="btn btn--quiet"
                        href={`#/lesson/${topic.id}`}
                      >
                        Review lesson
                      </a>
                    </>
                  ) : (
                    <a
                      className="btn btn--primary"
                      href={`#/lesson/${topic.id}`}
                    >
                      Open lesson
                      <IconArrow width={18} height={18} />
                    </a>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      </section>
    </div>
  );
}
