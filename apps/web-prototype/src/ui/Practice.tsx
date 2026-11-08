import { useEffect, useRef, useState, type ReactNode } from "react";
import { findSubject, findTopic } from "../content/fixtures.ts";
import type { Question } from "../content/types.ts";
import {
  evaluateChoice,
  type EvaluationResult,
} from "../domain/evaluation.ts";
import {
  isSessionActive,
  type ProgressState,
  type SessionAnswer,
} from "../domain/progress.ts";
import { plural } from "./bits.tsx";
import { IconArrow, IconCheck, IconClose, IconRetry } from "./icons.tsx";
import { NotFound } from "./NotFound.tsx";

interface PracticeProps {
  topicId: string;
  state: ProgressState;
  onSubmit: (question: Question, optionId: string) => EvaluationResult;
  onAdvance: (questionCount: number) => void;
  onStartPractice: (topicId: string, options?: { fresh?: boolean }) => void;
}

interface QuestionViewProps {
  question: Question;
  index: number;
  total: number;
  subjectName: string;
  topicTitle: string;
  existingAnswer?: SessionAnswer;
  onSubmit: (question: Question, optionId: string) => EvaluationResult;
  onAdvance: (questionCount: number) => void;
}

function QuestionView({
  question,
  index,
  total,
  subjectName,
  topicTitle,
  existingAnswer,
  onSubmit,
  onAdvance,
}: QuestionViewProps) {
  const [selected, setSelected] = useState<string | null>(
    existingAnswer?.lastSelectedOptionId ?? null,
  );
  const [result, setResult] = useState<EvaluationResult | null>(() =>
    existingAnswer
      ? evaluateChoice(question, existingAnswer.lastSelectedOptionId)
      : null,
  );
  const feedbackRef = useRef<HTMLDivElement>(null);
  const firstOptionRef = useRef<HTMLInputElement>(null);
  const questionRef = useRef<HTMLHeadingElement>(null);
  const hasMounted = useRef(false);

  useEffect(() => {
    window.scrollTo({ top: 0, behavior: "auto" });
    questionRef.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    if (!hasMounted.current) {
      hasMounted.current = true;
      return;
    }
    if (result) feedbackRef.current?.focus();
  }, [result]);

  const isSubmitted = result !== null;
  const attemptNumber = existingAnswer?.attempts ?? 0;
  const isLast = index === total - 1;

  function handleSubmit() {
    if (!selected || isSubmitted) return;
    setResult(onSubmit(question, selected));
  }

  function handleRetry() {
    setSelected(null);
    setResult(null);
    window.requestAnimationFrame(() => firstOptionRef.current?.focus());
  }

  const feedbackTitle =
    result?.verdict === "correct"
      ? attemptNumber > 1
        ? "Correct on retry."
        : "Correct."
      : result?.verdict === "incorrect"
        ? "Not quite."
        : "";

  return (
    <>
      <div className="practice-meta">
        <span className="label">{topicTitle}</span>
        <span className="practice-meta__count">
          {subjectName} · {index + 1}/{total}
        </span>
      </div>

      <h1 className="practice-question" ref={questionRef} tabIndex={-1}>
        {question.prompt}
      </h1>

      <form
        className="practice-form"
        onSubmit={(event) => {
          event.preventDefault();
          handleSubmit();
        }}
      >
        <fieldset className="options" disabled={isSubmitted}>
          <legend className="sr-only">Choose one answer</legend>
          {question.options.map((option, optionIndex) => {
            const isSelected = selected === option.id;
            const isCorrectOption = option.id === question.correctOptionId;
            const classes = ["option"];
            if (isSelected) classes.push("is-selected");
            if (isSubmitted) {
              if (isCorrectOption) classes.push("is-correct");
              if (isSelected && !isCorrectOption) classes.push("is-wrong");
            }

            return (
              <label key={option.id} className={classes.join(" ")}>
                <input
                  ref={optionIndex === 0 ? firstOptionRef : undefined}
                  type="radio"
                  name={`question-${question.id}`}
                  value={option.id}
                  checked={isSelected}
                  onChange={() => setSelected(option.id)}
                />
                <span className="option__key" aria-hidden="true">
                  {String.fromCharCode(65 + optionIndex)}
                </span>
                <span className="option__text">{option.text}</span>
                {isSubmitted && isCorrectOption && (
                  <span className="option__mark option__mark--correct">
                    <IconCheck width={18} height={18} />
                    <span className="sr-only">Correct answer</span>
                  </span>
                )}
                {isSubmitted && isSelected && !isCorrectOption && (
                  <span className="option__mark option__mark--wrong">
                    <IconClose width={18} height={18} />
                    <span className="sr-only">Your answer, incorrect</span>
                  </span>
                )}
              </label>
            );
          })}
        </fieldset>

        {!isSubmitted && (
          <div className="practice-actions">
            <p className="practice-hint" aria-live="polite">
              {selected
                ? "Ready to submit."
                : "Choose one option, then submit."}
            </p>
            <button
              type="submit"
              className="btn btn--primary"
              disabled={!selected}
            >
              Submit answer
              <IconArrow width={18} height={18} />
            </button>
          </div>
        )}
      </form>

      {result && (
        <div
          className={`feedback feedback--${result.verdict}`}
          ref={feedbackRef}
          tabIndex={-1}
          aria-live="polite"
        >
          <div className="feedback__head">
            <span className="label">Feedback</span>
            <h2 className="feedback__title">{feedbackTitle}</h2>
          </div>

          <p className="feedback__explanation">{result.explanation}</p>

          {result.verdict === "incorrect" && question.misconception && (
            <p className="feedback__aside">
              <strong>A common slip.</strong> {question.misconception}
            </p>
          )}

          <div className="feedback__actions">
            {result.verdict === "incorrect" && (
              <button
                type="button"
                className="btn btn--primary"
                onClick={handleRetry}
              >
                <IconRetry width={18} height={18} />
                Try again
              </button>
            )}

            <button
              type="button"
              className={
                result.verdict === "incorrect"
                  ? "btn btn--quiet"
                  : "btn btn--primary"
              }
              onClick={() => onAdvance(total)}
            >
              {isLast ? "See summary" : "Next question"}
              {result.verdict !== "incorrect" && (
                <IconArrow width={18} height={18} />
              )}
            </button>
          </div>
        </div>
      )}
    </>
  );
}

function SessionNotice({
  title,
  children,
  action,
}: {
  title: string;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="page page--practice">
      <div className="empty-state empty-state--practice">
        <p className="eyebrow">Practice</p>
        <h1 className="display">{title}</h1>
        <p className="lede">{children}</p>
        {action}
      </div>
    </div>
  );
}

export function Practice({
  topicId,
  state,
  onSubmit,
  onAdvance,
  onStartPractice,
}: PracticeProps) {
  const topic = findTopic(topicId);
  if (!topic) return <NotFound />;

  const subject = findSubject(topic.subjectId);
  const session = state.session;
  const active = isSessionActive(session);

  if (!session) {
    return (
      <SessionNotice
        title={topic.title}
        action={
          <button
            type="button"
            className="btn btn--primary"
            onClick={() => onStartPractice(topic.id)}
          >
            Start {plural(topic.questions.length, "question")}
            <IconArrow width={18} height={18} />
          </button>
        }
      >
        Three questions on {topic.title.toLowerCase()}. Nothing is timed, and
        feedback follows every attempt.
      </SessionNotice>
    );
  }

  if (session.topicId !== topic.id && active) {
    const other = findTopic(session.topicId);
    return (
      <SessionNotice
        title="One practice at a time."
        action={
          <a className="btn btn--primary" href={`#/practice/${session.topicId}`}>
            Resume {other?.title ?? "unfinished practice"}
            <IconArrow width={18} height={18} />
          </a>
        }
      >
        You have an unfinished session in {other?.title ?? "another topic"}. Finish
        it, or start this topic instead — the unfinished session will be
        replaced.
        <button
          type="button"
          className="text-button"
          onClick={() => onStartPractice(topic.id, { fresh: true })}
        >
          Start {topic.title} instead
        </button>
      </SessionNotice>
    );
  }

  if (session.completedAt) {
    return (
      <SessionNotice
        title="This practice is complete."
        action={
          <div className="button-row">
            <a className="btn btn--primary" href="#/summary">
              Review the session
              <IconArrow width={18} height={18} />
            </a>
            <button
              type="button"
              className="btn btn--quiet"
              onClick={() => onStartPractice(topic.id, { fresh: true })}
            >
              Practise again
            </button>
          </div>
        }
      >
        Your answers and explanations are still available in the session
        summary.
      </SessionNotice>
    );
  }

  const question = topic.questions[session.index];
  if (!question) {
    return (
      <SessionNotice
        title="That is the end of this session."
        action={
          <a className="btn btn--primary" href="#/summary">
            See summary
          </a>
        }
      >
        There are no more questions to show.
      </SessionNotice>
    );
  }

  const existingAnswer = session.answers.find(
    (answer) => answer.questionId === question.id,
  );
  const total = topic.questions.length;

  return (
    <div className="page page--practice">
      <div className="practice-top">
        <a className="back-link" href="#/">
          Save &amp; exit
        </a>
      </div>

      <ol className="segments" aria-label={`Question ${session.index + 1} of ${total}`}>
        {topic.questions.map((item, index) => (
          <li
            key={item.id}
            data-state={
              index < session.index
                ? "done"
                : index === session.index
                  ? "current"
                  : "upcoming"
            }
          >
            <span className="sr-only">
              Question {index + 1}
              {index < session.index ? ", answered" : ""}
              {index === session.index ? ", current" : ""}
            </span>
          </li>
        ))}
      </ol>

      <QuestionView
        key={`${session.id}:${question.id}`}
        question={question}
        index={session.index}
        total={total}
        subjectName={subject?.name ?? "Sample subject"}
        topicTitle={topic.title}
        existingAnswer={existingAnswer}
        onSubmit={onSubmit}
        onAdvance={onAdvance}
      />
    </div>
  );
}
