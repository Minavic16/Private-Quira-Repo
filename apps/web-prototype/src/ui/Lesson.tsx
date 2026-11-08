import { useEffect, useRef } from "react";
import { findSubject, findTopic } from "../content/fixtures.ts";
import type { ProgressState } from "../domain/progress.ts";
import { BackLink, plural } from "./bits.tsx";
import { IconArrow, IconCheck } from "./icons.tsx";
import { NotFound } from "./NotFound.tsx";

interface LessonProps {
  topicId: string;
  state: ProgressState;
  onComplete: (topicId: string) => void;
  onStartPractice: (topicId: string) => void;
}

export function Lesson({
  topicId,
  state,
  onComplete,
  onStartPractice,
}: LessonProps) {
  const topic = findTopic(topicId);
  const completed = Boolean(
    topic && state.completedLessons.includes(topic.id),
  );
  const practiceRef = useRef<HTMLButtonElement>(null);
  const wasCompleted = useRef(completed);

  useEffect(() => {
    if (!wasCompleted.current && completed) {
      practiceRef.current?.focus({ preventScroll: true });
    }
    wasCompleted.current = completed;
  }, [completed]);

  if (!topic) return <NotFound />;

  const subject = findSubject(topic.subjectId);

  function scrollToSection(sectionId: string) {
    const reduceMotion = window.matchMedia(
      "(prefers-reduced-motion: reduce)",
    ).matches;
    document.getElementById(sectionId)?.scrollIntoView({
      behavior: reduceMotion ? "auto" : "smooth",
      block: "start",
    });
  }

  return (
    <div className="page page--lesson">
      <BackLink href={`#/subject/${topic.subjectId}`}>
        {subject?.name ?? "Subject"}
      </BackLink>

      <header className="lesson-head">
        <div className="lesson-head__kicker">
          <span className="eyebrow">{subject?.name}</span>
          <span className="chip">{topic.level}</span>
        </div>
        <h1 className="display display--lesson">{topic.title}</h1>
        <p className="lede">{topic.summary}</p>
        <ul className="meta-row">
          <li>{plural(topic.minutes, "minute")}</li>
          <li>{plural(topic.questions.length, "practice question")}</li>
        </ul>
      </header>

      <div className="lesson-layout">
        <aside className="lesson-rail" aria-label="Lesson outline">
          <div className="lesson-rail__block">
            <span className="label">By the end</span>
            <ul className="objective-list">
              {topic.objectives.map((objective) => (
                <li key={objective}>
                  <span className="objective-list__mark" aria-hidden="true" />
                  {objective}
                </li>
              ))}
            </ul>
          </div>

          <div className="lesson-rail__block">
            <span className="label">In this lesson</span>
            <ol className="rail-list">
              {topic.sections.map((section, index) => (
                <li key={section.id}>
                  <button
                    type="button"
                    onClick={() => scrollToSection(section.id)}
                  >
                    <span>{String(index + 1).padStart(2, "0")}</span>
                    {section.title}
                  </button>
                </li>
              ))}
            </ol>
          </div>
        </aside>

        <article className="lesson-body" aria-label={`${topic.title} lesson`}>
          {topic.sections.map((section, index) => (
            <section
              className="lesson-section"
              id={section.id}
              key={section.id}
              aria-labelledby={`${section.id}-title`}
            >
              <div className="lesson-section__head">
                <span className="lesson-section__num" aria-hidden="true">
                  {String(index + 1).padStart(2, "0")}
                </span>
                <div>
                  <span className="label">{section.label}</span>
                  <h2 id={`${section.id}-title`} className="lesson-section__title">
                    {section.title}
                  </h2>
                </div>
              </div>

              <div className="prose">
                {section.paragraphs.map((paragraph) => (
                  <p key={paragraph}>{paragraph}</p>
                ))}
              </div>

              {section.example && (
                <div className="worked">
                  <span className="label">{section.example.title}</span>
                  <ol className="worked__lines">
                    {section.example.lines.map((line) => (
                      <li key={line}>{line}</li>
                    ))}
                  </ol>
                  {section.example.note && (
                    <p className="worked__note">{section.example.note}</p>
                  )}
                </div>
              )}
            </section>
          ))}

          <section className="lesson-finish" aria-labelledby="finish-title">
            <span className="label">Check your understanding</span>
            <h2 id="finish-title">
              {completed ? "Lesson complete." : "Ready to practise?"}
            </h2>
            <p>
              {completed
                ? "Answer three questions to check what stuck."
                : "Mark the lesson complete when you have read it, then answer three questions. Every attempt gets feedback."}
            </p>

            <div className="lesson-finish__actions">
              {completed ? (
                <button
                  ref={practiceRef}
                  type="button"
                  className="btn btn--primary"
                  onClick={() => onStartPractice(topic.id)}
                >
                  Practise {plural(topic.questions.length, "question")}
                  <IconArrow width={18} height={18} />
                </button>
              ) : (
                <button
                  type="button"
                  className="btn btn--primary"
                  onClick={() => onComplete(topic.id)}
                >
                  Finish lesson
                  <IconCheck width={18} height={18} />
                </button>
              )}
            </div>
          </section>
        </article>
      </div>
    </div>
  );
}
