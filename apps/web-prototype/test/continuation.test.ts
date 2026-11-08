import test from "node:test";
import assert from "node:assert/strict";
import { studyCatalog } from "../src/content/catalog.ts";
import type { StudyCatalog, Topic } from "../src/content/types.ts";
import { deriveContinuation } from "../src/domain/continuation.ts";
import {
  advanceSession,
  createEmptyProgress,
  finishSession,
  markLessonComplete,
  recordAttempt,
  setActiveExam,
  setSelectedExams,
  setSelectedSubjects,
  startSession,
  type ProgressState,
} from "../src/domain/progress.ts";

const MATH_TOPIC = "math.quadratic-equations";
const ENGLISH_TOPIC = "english.concord";
const AT = "2026-10-29T08:00:00.000Z";

type Outcome = "correct" | "retry" | "unsolved";

function configured(
  examIds = ["jamb-utme"],
  subjectIds = ["mathematics"],
) {
  let state = setSelectedExams(createEmptyProgress(), examIds);
  state = setSelectedSubjects(state, subjectIds);
  return state;
}

function topicById(id: string): Topic {
  const topic = studyCatalog.subjects
    .flatMap((subject) => subject.topics)
    .find((item) => item.id === id);
  assert.ok(topic, `fixture topic ${id} should exist`);
  return topic;
}

function completeTopic(
  state: ProgressState,
  topicId: string,
  outcomes: Outcome[],
): ProgressState {
  const topic = topicById(topicId);
  const wrongOption = (questionId: string) => {
    const question = topic.questions.find((item) => item.id === questionId);
    assert.ok(question);
    return question.options.find(
      (option) => option.id !== question.correctOptionId,
    )?.id;
  };

  let next = startSession(state, topicId, "session-1", AT);
  outcomes.forEach((outcome, index) => {
    const question = topic.questions[index];
    assert.ok(question, `fixture question ${index + 1} should exist`);
    const wrong = wrongOption(question.id);
    assert.ok(wrong);

    if (outcome === "correct") {
      next = recordAttempt(next, {
        topicId,
        questionId: question.id,
        optionId: question.correctOptionId,
        correct: true,
        at: AT,
        attemptId: `attempt-${index}-1`,
      });
    } else {
      next = recordAttempt(next, {
        topicId,
        questionId: question.id,
        optionId: wrong,
        correct: false,
        at: AT,
        attemptId: `attempt-${index}-1`,
      });
      if (outcome === "retry") {
        next = recordAttempt(next, {
          topicId,
          questionId: question.id,
          optionId: question.correctOptionId,
          correct: true,
          at: AT,
          attemptId: `attempt-${index}-2`,
        });
      }
    }

    next = advanceSession(next, topic.questions.length, AT);
  });

  return finishSession(next, AT);
}

const splitCatalog: StudyCatalog = {
  exams: [
    { id: "math-exam", name: "Math exam", subjectIds: ["mathematics"] },
    { id: "english-exam", name: "English exam", subjectIds: ["english"] },
  ],
  subjects: studyCatalog.subjects,
};

test("without goals or subjects the continuation asks for setup", () => {
  assert.deepEqual(deriveContinuation(createEmptyProgress(), studyCatalog), {
    kind: "setup",
    missing: "both",
  });
});

test("an exam goal without subjects asks for subjects", () => {
  let state = setSelectedExams(createEmptyProgress(), ["jamb-utme"]);
  state = setSelectedSubjects(state, []);

  assert.deepEqual(deriveContinuation(state, studyCatalog), {
    kind: "setup",
    missing: "subjects",
  });
});

test("subjects without an exam goal ask for an exam", () => {
  const state = setSelectedSubjects(createEmptyProgress(), ["mathematics"]);

  assert.deepEqual(deriveContinuation(state, studyCatalog), {
    kind: "setup",
    missing: "exam",
  });
});

test("an untouched topic is not a recommendation", () => {
  assert.deepEqual(deriveContinuation(configured(), studyCatalog), {
    kind: "none",
  });
});

test("an unfinished session is resumed with its question position", () => {
  const started = startSession(
    configured(),
    MATH_TOPIC,
    "session-1",
    AT,
  );
  const advanced = advanceSession(started, 3, AT);
  const continuation = deriveContinuation(advanced, studyCatalog);

  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "resume");
  assert.equal(continuation.topic.id, MATH_TOPIC);
  assert.equal(continuation.questionNumber, 2);
});

test("an unfinished session is resumable before study setup is complete", () => {
  const started = startSession(
    createEmptyProgress(),
    MATH_TOPIC,
    "session-1",
    AT,
  );
  const continuation = deriveContinuation(started, studyCatalog);

  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "resume");
});

test("a completed session with a first-try miss is worth reviewing", () => {
  const completed = completeTopic(configured(), MATH_TOPIC, [
    "correct",
    "retry",
    "correct",
  ]);
  const continuation = deriveContinuation(completed, studyCatalog);

  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "review");
  assert.equal(continuation.topic.id, MATH_TOPIC);
});

test("a completed session with an unsolved question is worth reviewing", () => {
  const completed = completeTopic(configured(), MATH_TOPIC, [
    "correct",
    "unsolved",
    "correct",
  ]);
  const continuation = deriveContinuation(completed, studyCatalog);

  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "review");
});

test("a completed session with only first-try successes is not reviewed", () => {
  const completed = completeTopic(configured(), MATH_TOPIC, [
    "correct",
    "correct",
    "correct",
  ]);

  assert.deepEqual(deriveContinuation(completed, studyCatalog), {
    kind: "none",
  });
});

test("a completed lesson without practice is recommended for practice", () => {
  const studied = markLessonComplete(configured(), MATH_TOPIC);
  const continuation = deriveContinuation(studied, studyCatalog);

  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "practise");
  assert.equal(continuation.topic.id, MATH_TOPIC);
});

test("unresolved practice questions are a revision recommendation", () => {
  const topic = topicById(MATH_TOPIC);
  const question = topic.questions[0];
  assert.ok(question);
  let state = startSession(configured(), MATH_TOPIC, "session-1", AT);
  state = recordAttempt(state, {
    topicId: MATH_TOPIC,
    questionId: question.id,
    optionId: question.options.find(
      (option) => option.id !== question.correctOptionId,
    )?.id ?? "a",
    correct: false,
    at: AT,
    attemptId: "attempt-1",
  });
  state = { ...state, session: null };

  const continuation = deriveContinuation(state, studyCatalog);
  assert.equal(continuation.kind, "topic");
  if (continuation.kind !== "topic") return;
  assert.equal(continuation.action, "practise");
  assert.equal(continuation.topic.id, MATH_TOPIC);
});

test("fully solved practice with the lesson read yields no recommendation", () => {
  let state = markLessonComplete(configured(), MATH_TOPIC);
  state = completeTopic(state, MATH_TOPIC, [
    "correct",
    "correct",
    "correct",
  ]);

  assert.deepEqual(deriveContinuation(state, studyCatalog), {
    kind: "none",
  });
});

test("the active goal narrows the recommendation", () => {
  let state = setSelectedExams(createEmptyProgress(), [
    "math-exam",
    "english-exam",
  ]);
  state = setSelectedSubjects(state, ["mathematics", "english"]);
  state = markLessonComplete(state, ENGLISH_TOPIC);

  assert.deepEqual(deriveContinuation(state, splitCatalog), {
    kind: "none",
  });

  const english = deriveContinuation(
    setActiveExam(state, "english-exam"),
    splitCatalog,
  );
  assert.equal(english.kind, "topic");
  if (english.kind !== "topic") return;
  assert.equal(english.action, "practise");
  assert.equal(english.topic.id, ENGLISH_TOPIC);
});

test("a selected subject outside the active goal still needs setup", () => {
  let state = setSelectedExams(createEmptyProgress(), ["english-exam"]);
  state = setSelectedSubjects(state, ["mathematics"]);

  assert.deepEqual(deriveContinuation(state, splitCatalog), {
    kind: "setup",
    missing: "subjects",
  });
});
