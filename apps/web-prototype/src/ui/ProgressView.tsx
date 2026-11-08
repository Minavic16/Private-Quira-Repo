import { allTopics, findSubject } from "../content/fixtures.ts";
import {
  overallStats,
  topicStats,
  type ProgressState,
} from "../domain/progress.ts";
import { PageHead, formatAccuracy, plural } from "./bits.tsx";
import { IconArrow, IconCheck } from "./icons.tsx";

interface ProgressViewProps {
  state: ProgressState;
  onReset: () => void;
}

export function ProgressView({ state, onReset }: ProgressViewProps) {
  const stats = overallStats(state);
  const empty = stats.attempts === 0 && stats.lessonsCompleted === 0;
  const touchedTopics = allTopics.filter(
    (topic) =>
      topicStats(state, topic.id).attempts > 0 ||
      state.completedLessons.includes(topic.id),
  );

  function handleReset() {
    const confirmed = window.confirm(
      "Reset the progress and study setup stored on this device? This cannot be undone.",
    );
    if (confirmed) onReset();
  }

  return (
    <div className="page page--narrow">
      <PageHead
        eyebrow="Your record"
        title="Progress"
        lede="Your study record on this device."
      />

      {empty ? (
        <div className="empty-panel">
          <div>
            <span className="label">No progress yet</span>
            <h2>Finish a lesson or a practice session.</h2>
            <p>Your record will start here.</p>
          </div>
          <a className="btn btn--primary" href="#/learn">
            Choose a subject
            <IconArrow width={18} height={18} />
          </a>
        </div>
      ) : (
        <>
          <dl className="stat-grid">
            <div>
              <dt>Answer attempts</dt>
              <dd>{stats.attempts}</dd>
              <span>{plural(stats.firstAttempts, "first attempt")}</span>
            </div>
            <div>
              <dt>First-try accuracy</dt>
              <dd>{formatAccuracy(stats.accuracy)}</dd>
              <span>
                {stats.firstAttempts === 0
                  ? "No first attempts yet"
                  : `${stats.firstCorrect} of ${stats.firstAttempts}`}
              </span>
            </div>
            <div>
              <dt>Lessons completed</dt>
              <dd>{stats.lessonsCompleted}</dd>
              <span>Marked complete by you</span>
            </div>
            <div>
              <dt>Study days</dt>
              <dd>{stats.activeDays}</dd>
              <span>Days with at least one answer</span>
            </div>
          </dl>

          <section className="section" aria-labelledby="topic-progress-title">
            <div className="section-head">
              <h2 id="topic-progress-title">By topic</h2>
            </div>

            <div
              className="topic-table"
              role="table"
              aria-label="Progress by topic"
            >
              <div
                className="topic-table__row topic-table__row--head"
                role="row"
              >
                <span role="columnheader">Topic</span>
                <span role="columnheader">Attempts</span>
                <span role="columnheader">Completion</span>
                <span role="columnheader">First-try accuracy</span>
              </div>

              {touchedTopics.map((topic) => {
                const topicStat = topicStats(state, topic.id);
                const completed = state.completedLessons.includes(topic.id);
                const subject = findSubject(topic.subjectId);

                return (
                  <div className="topic-table__row" role="row" key={topic.id}>
                    <span className="topic-table__topic" role="cell">
                      <a href={`#/subject/${topic.subjectId}`}>{topic.title}</a>
                      <em>{subject?.name}</em>
                    </span>
                    <span role="cell" data-label="Attempts">
                      {topicStat.attempts}
                    </span>
                    <span role="cell" data-label="Completion">
                      {completed ? (
                        <span className="inline-status">
                          <IconCheck width={14} height={14} />
                          Lesson read
                        </span>
                      ) : (
                        "Not yet"
                      )}
                    </span>
                    <span role="cell" data-label="First-try accuracy">
                      {formatAccuracy(topicStat.accuracy)}
                    </span>
                  </div>
                );
              })}
            </div>
          </section>

          <div className="data-control">
            <div>
              <span className="label">Data on this device</span>
              <p>
                Progress and study setup are stored locally in this browser. It
                is not synced to an account, and clearing site data will remove
                it.
              </p>
            </div>
            <button type="button" className="text-button" onClick={handleReset}>
              Reset study data
            </button>
          </div>
        </>
      )}
    </div>
  );
}
