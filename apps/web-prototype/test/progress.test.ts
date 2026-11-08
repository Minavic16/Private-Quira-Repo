import test from "node:test";
import assert from "node:assert/strict";
import {
  advanceSession,
  createEmptyProgress,
  finishSession,
  markLessonComplete,
  overallStats,
  parseProgress,
  recordAttempt,
  serializeProgress,
  sessionSummary,
  setActiveExam,
  setSelectedExams,
  setSelectedSubjects,
  startFreshSession,
  startSession,
  topicStats,
  type ProgressState,
} from "../src/domain/progress.ts";

const TOPIC = "math.quadratic-equations";
const AT = "2026-10-29T08:00:00.000Z";

function sessionWithAttempt(
  correct = true,
  secondCorrect?: boolean,
): ProgressState {
  let state = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  state = recordAttempt(state, {
    topicId: TOPIC,
    questionId: "q1",
    optionId: correct ? "a" : "b",
    correct,
    at: AT,
    attemptId: "attempt-1",
  });

  if (secondCorrect !== undefined) {
    state = recordAttempt(state, {
      topicId: TOPIC,
      questionId: "q1",
      optionId: secondCorrect ? "a" : "b",
      correct: secondCorrect,
      at: AT,
      attemptId: "attempt-2",
    });
  }

  return state;
}

test("empty progress has the documented shape", () => {
  const state = createEmptyProgress();

  assert.equal(state.version, 1);
  assert.deepEqual(state.attempts, []);
  assert.deepEqual(state.completedLessons, []);
  assert.equal(state.session, null);
  assert.equal(state.lastTopicId, null);
  assert.deepEqual(state.selectedExamIds, []);
  assert.equal(state.activeExamId, null);
  assert.deepEqual(state.selectedSubjectIds, []);
});

test("progress survives a serialise and parse round trip", () => {
  let state = sessionWithAttempt(false, true);
  state = setSelectedExams(state, ["jamb-utme", "waec"]);
  state = setActiveExam(state, "waec");
  state = setSelectedSubjects(state, ["mathematics", "physics"]);
  const parsed = parseProgress(serializeProgress(state));

  assert.deepEqual(parsed, state);
});

test("legacy snapshots without study setup parse with empty selections", () => {
  const legacy = {
    ...structuredClone(sessionWithAttempt(true)),
  } as unknown as Record<string, unknown>;
  delete legacy.selectedExamIds;
  delete legacy.activeExamId;
  delete legacy.selectedSubjectIds;

  const parsed = parseProgress(JSON.stringify(legacy));

  assert.equal(parsed.attempts.length, 1);
  assert.ok(parsed.session);
  assert.deepEqual(parsed.selectedExamIds, []);
  assert.equal(parsed.activeExamId, null);
  assert.deepEqual(parsed.selectedSubjectIds, []);
});

test("legacy session answers without a first choice still parse", () => {
  const state = sessionWithAttempt(false, true);
  assert.ok(state.session);
  const legacy = structuredClone(state);
  const legacyAnswer = legacy.session?.answers[0];
  assert.ok(legacyAnswer);
  delete legacyAnswer.firstSelectedOptionId;

  const parsed = parseProgress(JSON.stringify(legacy));
  assert.equal(parsed.session?.answers[0].firstSelectedOptionId, undefined);
  assert.equal(parsed.session?.answers[0].lastSelectedOptionId, "a");
});

test("malformed, missing or future-version snapshots are treated as empty", () => {
  for (const raw of [
    null,
    "",
    "not json",
    "[]",
    JSON.stringify({ version: 2, attempts: [] }),
    JSON.stringify({ ...createEmptyProgress(), attempts: [{ bad: true }] }),
    JSON.stringify({ ...createEmptyProgress(), session: { nope: true } }),
    JSON.stringify({ ...createEmptyProgress(), completedLessons: "none" }),
    JSON.stringify({ ...createEmptyProgress(), selectedExamIds: "jamb-utme" }),
    JSON.stringify({ ...createEmptyProgress(), selectedExamIds: [1] }),
    JSON.stringify({ ...createEmptyProgress(), selectedSubjectIds: [null] }),
  ]) {
    assert.deepEqual(parseProgress(raw), createEmptyProgress(), String(raw));
  }
});

test("an unfinished session for the same topic is resumed", () => {
  const started = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  const resumed = startSession(started, TOPIC, "session-2", AT);

  assert.equal(resumed.session?.id, "session-1");
  assert.equal(resumed.lastTopicId, TOPIC);
});

test("a fresh session replaces the current one and resets the index", () => {
  const started = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  const advanced = advanceSession(started, 3, AT);
  const fresh = startFreshSession(advanced, TOPIC, "session-2", AT);

  assert.equal(fresh.session?.id, "session-2");
  assert.equal(fresh.session?.index, 0);
  assert.deepEqual(fresh.session?.answers, []);
});

test("recording an attempt tracks the first try separately from retries", () => {
  const state = sessionWithAttempt(false, true);
  const answer = state.session?.answers[0];

  assert.ok(answer);
  assert.equal(answer.attempts, 2);
  assert.equal(answer.firstTryCorrect, false);
  assert.equal(answer.solved, true);
  assert.equal(answer.firstSelectedOptionId, "b");
  assert.equal(answer.lastSelectedOptionId, "a");
  assert.equal(state.attempts.length, 2);
  assert.deepEqual(
    state.attempts.map((attempt) => attempt.attemptNumber),
    [1, 2],
  );
});

test("recording a second attempt does not duplicate the session answer", () => {
  const state = sessionWithAttempt(false, true);
  assert.equal(state.session?.answers.length, 1);
});

test("attempts are ignored without an active matching session", () => {
  const empty = createEmptyProgress();
  const input = {
    topicId: TOPIC,
    questionId: "q1",
    optionId: "a",
    correct: true,
    at: AT,
    attemptId: "attempt-1",
  };

  assert.equal(recordAttempt(empty, input).attempts.length, 0);

  const completed = finishSession(
    startSession(empty, TOPIC, "session-1", AT),
    AT,
  );
  assert.equal(recordAttempt(completed, input).attempts.length, 0);

  const otherTopic = startSession(empty, "english.concord", "session-2", AT);
  assert.equal(recordAttempt(otherTopic, input).attempts.length, 0);
});

test("advancing reaches completion only after the final question", () => {
  const started = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  const second = advanceSession(started, 3, AT);
  assert.equal(second.session?.index, 1);
  assert.equal(second.session?.completedAt, undefined);

  const third = advanceSession(second, 3, AT);
  assert.equal(third.session?.index, 2);
  assert.equal(third.session?.completedAt, undefined);

  const completed = advanceSession(third, 3, AT);
  assert.equal(completed.session?.index, 3);
  assert.equal(completed.session?.completedAt, AT);
});

test("finishing is idempotent and keeps the first completion time", () => {
  const started = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  const first = finishSession(started, AT);
  const second = finishSession(first, "2026-10-30T09:00:00.000Z");

  assert.equal(second.session?.completedAt, AT);
});

test("lessons are marked complete once and update the last topic", () => {
  const once = markLessonComplete(createEmptyProgress(), TOPIC);
  const twice = markLessonComplete(once, TOPIC);

  assert.deepEqual(twice.completedLessons, [TOPIC]);
  assert.equal(twice.lastTopicId, TOPIC);
});

test("topic stats separate first attempts from retries", () => {
  const state = sessionWithAttempt(false, true);
  const stats = topicStats(state, TOPIC);

  assert.equal(stats.attempts, 2);
  assert.equal(stats.firstAttempts, 1);
  assert.equal(stats.firstCorrect, 0);
  assert.equal(stats.accuracy, 0);
  assert.equal(stats.recentAccuracy, 0);
  assert.equal(stats.solvedQuestions, 1);
  assert.equal(stats.lastPractisedAt, AT);
  assert.equal(topicStats(createEmptyProgress(), TOPIC).accuracy, null);
});

test("overall stats count unique study days and touched topics", () => {
  let state = sessionWithAttempt(true);
  state = recordAttempt(state, {
    topicId: TOPIC,
    questionId: "q2",
    optionId: "a",
    correct: false,
    at: "2026-10-30T10:30:00.000Z",
    attemptId: "attempt-3",
  });
  state = markLessonComplete(state, TOPIC);

  const stats = overallStats(state);
  assert.equal(stats.attempts, 2);
  assert.equal(stats.firstAttempts, 2);
  assert.equal(stats.firstCorrect, 1);
  assert.equal(stats.accuracy, 0.5);
  assert.equal(stats.activeDays, 2);
  assert.equal(stats.topicsTouched, 1);
  assert.equal(stats.lessonsCompleted, 1);
});

test("session summary reports first tries, solved questions and total attempts", () => {
  let state = sessionWithAttempt(false, true);
  state = recordAttempt(state, {
    topicId: TOPIC,
    questionId: "q2",
    optionId: "c",
    correct: true,
    at: AT,
    attemptId: "attempt-3",
  });
  assert.ok(state.session);

  assert.deepEqual(sessionSummary(state.session), {
    answered: 2,
    firstTryCorrect: 1,
    solved: 2,
    attempts: 3,
  });
});

test("study setup selections are deduplicated and keep a valid active goal", () => {
  let state = setSelectedExams(createEmptyProgress(), [
    "jamb-utme",
    "waec",
    "jamb-utme",
  ]);
  assert.deepEqual(state.selectedExamIds, ["jamb-utme", "waec"]);
  assert.equal(state.activeExamId, "jamb-utme");

  state = setActiveExam(state, "waec");
  assert.equal(state.activeExamId, "waec");

  state = setSelectedExams(state, ["waec", "waec"]);
  assert.deepEqual(state.selectedExamIds, ["waec"]);
  assert.equal(state.activeExamId, "waec");

  state = setSelectedExams(state, []);
  assert.deepEqual(state.selectedExamIds, []);
  assert.equal(state.activeExamId, null);
});

test("an active goal must be one of the selected goals", () => {
  const state = setSelectedExams(createEmptyProgress(), ["jamb-utme"]);

  assert.equal(setActiveExam(state, "waec"), state);
  assert.equal(setActiveExam(state, "jamb-utme").activeExamId, "jamb-utme");
});

test("subject selections are deduplicated and can be cleared", () => {
  const selected = setSelectedSubjects(createEmptyProgress(), [
    "mathematics",
    "physics",
    "mathematics",
  ]);
  assert.deepEqual(selected.selectedSubjectIds, ["mathematics", "physics"]);

  assert.deepEqual(
    setSelectedSubjects(selected, []).selectedSubjectIds,
    [],
  );
});

test("a stale active goal falls back to the first selected goal", () => {
  const parsed = parseProgress(
    JSON.stringify({
      ...createEmptyProgress(),
      selectedExamIds: ["jamb-utme", "waec"],
      activeExamId: "unknown-exam",
      selectedSubjectIds: ["mathematics"],
    }),
  );

  assert.equal(parsed.activeExamId, "jamb-utme");
});

test("changing the active goal preserves learning history", () => {
  let state = sessionWithAttempt(false, true);
  state = markLessonComplete(state, TOPIC);
  state = setSelectedExams(state, ["jamb-utme", "waec"]);
  const switched = setActiveExam(state, "waec");

  assert.equal(switched.activeExamId, "waec");
  assert.deepEqual(switched.attempts, state.attempts);
  assert.deepEqual(switched.completedLessons, state.completedLessons);
  assert.deepEqual(switched.session, state.session);
  assert.equal(switched.lastTopicId, state.lastTopicId);
  assert.deepEqual(switched.selectedSubjectIds, state.selectedSubjectIds);
});

test("domain updates do not mutate the previous state", () => {
  const state = startSession(createEmptyProgress(), TOPIC, "session-1", AT);
  const snapshot = structuredClone(state);
  const next = recordAttempt(state, {
    topicId: TOPIC,
    questionId: "q1",
    optionId: "a",
    correct: true,
    at: AT,
    attemptId: "attempt-1",
  });

  assert.deepEqual(state, snapshot);
  assert.notEqual(next, state);
  assert.notEqual(next.session, state.session);
});
