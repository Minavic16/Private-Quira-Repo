import { findSubject, findTopic } from "../content/fixtures.ts";
import { correctOption } from "../domain/evaluation.ts";
import {
  sessionSummary,
  type ProgressState,
} from "../domain/progress.ts";
import { IconArrow, IconCheck, IconClose, IconRetry } from "./icons.tsx";

interface SummaryProps {
  state: ProgressState;
  onStartPractice: (topicId: string, options?: { fresh?: boolean }) => void;
}

export function Summary({ state, onStartPractice }: SummaryProps) {
  const session = state.session;

  if (!session) {
    return (
      <div className="page page--narrow empty-state">
        <p className="eyebrow">Session summary</p>
        <h1 className="display">Nothing to review yet.</h1>
        <p className="lede">
          Complete a practice session and its summary will appear here.
        </p>
        <a className="btn btn--primary" href="#/">
          Back to Today
        </a>
      </div>
    );
  }

  const topic = findTopic(session.topicId);
  const subject = topic ? findSubject(topic.subjectId) : undefined;

  if (!session.completedAt) {
    return (
      <div className="page page--narrow empty-state">
        <p className="eyebrow">Session in progress</p>
        <h1 className="display">Finish the questions first.</h1>
        <p className="lede">
          You have answered {session.answers.length} of{" "}
          {topic?.questions.length ?? 3} questions in{" "}
          {topic?.title ?? "this topic"}.
        </p>
        <div className="button-row">
          <a className="btn btn--primary" href={`#/practice/${session.topicId}`}>
            Resume practice
            <IconArrow width={18} height={18} />
          </a>
          <a className="btn btn--quiet" href="#/">
            Back to Today
          </a>
        </div>
      </div>
    );
  }

  const summary = sessionSummary(session);
  const total = topic?.questions.length ?? summary.answered;

  return (
    <div className="page page--summary">
      <header className="page-head page-head--summary">
        <p className="eyebrow">Session complete · {subject?.name}</p>
        <h1 className="display">{topic?.title ?? "Session summary"}</h1>
        <p className="lede">
          First tries are scored separately from retries. Every attempt is shown
          below.
        </p>
      </header>

      <section className="summary-panel" aria-labelledby="summary-stats">
        <h2 id="summary-stats" className="sr-only">
          Session results
        </h2>
        <dl className="summary-stats">
          <div>
            <dt>First-try score</dt>
            <dd>
              {summary.firstTryCorrect}
              <span>/{total}</span>
            </dd>
          </div>
          <div>
            <dt>Total attempts</dt>
            <dd>{summary.attempts}</dd>
          </div>
          <div>
            <dt>Solved by the end</dt>
            <dd>
              {summary.solved}
              <span>/{total}</span>
            </dd>
          </div>
        </dl>
        <div className="summary-bar" aria-hidden="true">
          {topic?.questions.map((question) => {
            const answer = session.answers.find(
              (item) => item.questionId === question.id,
            );
            return (
              <span
                key={question.id}
                data-state={
                  answer?.firstTryCorrect
                    ? "correct"
                    : answer?.solved
                      ? "retried"
                      : "wrong"
                }
              />
            );
          })}
        </div>
      </section>

      <section className="section" aria-labelledby="review-title">
        <div className="section-head">
          <h2 id="review-title">Answer by answer</h2>
        </div>

        <ol className="review-list">
          {topic?.questions.map((question, index) => {
            const answer = session.answers.find(
              (item) => item.questionId === question.id,
            );
            const chosen = question.options.find(
              (option) => option.id === answer?.lastSelectedOptionId,
            );
            const firstChosen = question.options.find(
              (option) =>
                option.id ===
                (answer?.firstSelectedOptionId ?? answer?.lastSelectedOptionId),
            );
            const correct = correctOption(question);
            const changedAnswer = Boolean(
              answer && answer.attempts > 1 && !answer.firstTryCorrect,
            );
            const stateLabel = !answer
              ? "Not reached"
              : answer.firstTryCorrect
                ? "Correct first try"
                : answer.solved
                  ? "Correct after retry"
                  : "Not solved";

            return (
              <li className="review-item" key={question.id}>
                <div className="review-item__head">
                  <span className="review-item__num">
                    {String(index + 1).padStart(2, "0")}
                  </span>
                  <div className="review-item__title">
                    <p>{question.prompt}</p>
                    <span
                      className={`chip ${
                        answer?.firstTryCorrect
                          ? "chip--good"
                          : answer?.solved
                            ? "chip--warm"
                            : "chip--quiet"
                      }`}
                    >
                      {answer?.firstTryCorrect ? (
                        <IconCheck width={14} height={14} />
                      ) : answer?.solved ? (
                        <IconRetry width={14} height={14} />
                      ) : (
                        <IconClose width={14} height={14} />
                      )}
                      {stateLabel}
                    </span>
                  </div>
                </div>

                <dl className="review-answers">
                  {changedAnswer ? (
                    <>
                      <div>
                        <dt>First try</dt>
                        <dd>
                          {firstChosen
                            ? `${firstChosen.id.toUpperCase()}. ${firstChosen.text}`
                            : "No answer"}
                        </dd>
                      </div>
                      <div>
                        <dt>Final answer</dt>
                        <dd>
                          {chosen
                            ? `${chosen.id.toUpperCase()}. ${chosen.text}`
                            : "No answer"}
                        </dd>
                      </div>
                    </>
                  ) : (
                    <div>
                      <dt>Your answer</dt>
                      <dd>
                        {chosen
                          ? `${chosen.id.toUpperCase()}. ${chosen.text}`
                          : "No answer"}
                      </dd>
                    </div>
                  )}
                  {!answer?.solved && (
                    <div>
                      <dt>Correct answer</dt>
                      <dd>
                        {correct
                          ? `${correct.id.toUpperCase()}. ${correct.text}`
                          : "—"}
                      </dd>
                    </div>
                  )}
                </dl>

                <details className="review-details">
                  <summary>
                    <span>Read the explanation</span>
                  </summary>
                  <p>{question.explanation}</p>
                </details>
              </li>
            );
          })}
        </ol>
      </section>

      <div className="summary-actions">
        <button
          type="button"
          className="btn btn--primary"
          onClick={() => onStartPractice(session.topicId, { fresh: true })}
        >
          Practise this topic again
          <IconArrow width={18} height={18} />
        </button>
        <a className="btn btn--quiet" href="#/">
          Back to Today
        </a>
      </div>
    </div>
  );
}
