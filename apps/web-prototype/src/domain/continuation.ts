import type {
  ExamGoal,
  StudyCatalog,
  Subject,
  Topic,
} from "../content/types.ts";
import type { PracticeSession, ProgressState } from "./progress.ts";

export type ContinuationAction = "resume" | "review" | "practise";

export interface TopicContinuation {
  kind: "topic";
  action: ContinuationAction;
  topic: Topic;
  subject: Subject;
  /** 1-based question position for an unfinished session. */
  questionNumber?: number;
}

export interface SetupContinuation {
  kind: "setup";
  missing: "exam" | "subjects" | "both";
}

export interface NoContinuation {
  kind: "none";
}

export type Continuation =
  | TopicContinuation
  | SetupContinuation
  | NoContinuation;

interface TopicEntry {
  topic: Topic;
  subject: Subject;
}

function findTopicEntry(
  catalog: StudyCatalog,
  topicId: string,
): TopicEntry | undefined {
  for (const subject of catalog.subjects) {
    const topic = subject.topics.find((item) => item.id === topicId);
    if (topic) return { topic, subject };
  }
  return undefined;
}

function activeExam(
  state: ProgressState,
  catalog: StudyCatalog,
): ExamGoal | undefined {
  const selected = new Set(state.selectedExamIds);
  return (
    catalog.exams.find(
      (exam) => exam.id === state.activeExamId && selected.has(exam.id),
    ) ?? catalog.exams.find((exam) => selected.has(exam.id))
  );
}

function relevantSubjects(
  state: ProgressState,
  catalog: StudyCatalog,
): Subject[] {
  const exam = activeExam(state, catalog);
  const selected = new Set(state.selectedSubjectIds);
  const allowed = new Set(exam?.subjectIds ?? []);

  return catalog.subjects.filter(
    (subject) =>
      selected.has(subject.id) &&
      (allowed.size === 0 || allowed.has(subject.id)),
  );
}

function missingSetup(
  state: ProgressState,
  catalog: StudyCatalog,
): SetupContinuation["missing"] | null {
  const knownExamIds = new Set(catalog.exams.map((exam) => exam.id));
  const knownSubjectIds = new Set<string>(
    catalog.subjects.map((subject) => subject.id),
  );
  const hasExam = state.selectedExamIds.some((id) => knownExamIds.has(id));
  const hasSubject = state.selectedSubjectIds.some((id) =>
    knownSubjectIds.has(id),
  );

  if (!hasExam && !hasSubject) return "both";
  if (!hasExam) return "exam";
  if (!hasSubject) return "subjects";
  if (relevantSubjects(state, catalog).length === 0) return "subjects";
  return null;
}

/**
 * A finished session is worth reviewing only when it contains evidence of a
 * gap: a first try that missed, or a question the session did not reach.
 */
function needsReview(
  session: PracticeSession,
  topic: Topic,
): boolean {
  if (session.answers.some((answer) => !answer.firstTryCorrect)) return true;
  const answered = new Set(
    session.answers.map((answer) => answer.questionId),
  );
  return topic.questions.some((question) => !answered.has(question.id));
}

/**
 * Explicit recommendation rule. It never treats an untouched topic as a
 * recommendation. A topic qualifies only when there is evidence of a revision
 * need, or a lesson has been read but not yet practised.
 */
function recommendationFor(
  state: ProgressState,
  subjects: Subject[],
): TopicEntry | undefined {
  const revision: TopicEntry[] = [];
  const nextPractice: TopicEntry[] = [];

  for (const subject of subjects) {
    for (const topic of subject.topics) {
      const attempts = state.attempts.filter(
        (attempt) => attempt.topicId === topic.id,
      );
      const solved = new Set(
        attempts
          .filter((attempt) => attempt.correct)
          .map((attempt) => attempt.questionId),
      );
      const hasUnsolvedQuestion = topic.questions.some(
        (question) => !solved.has(question.id),
      );

      if (attempts.length > 0 && hasUnsolvedQuestion) {
        revision.push({ topic, subject });
        continue;
      }

      const lessonRead = state.completedLessons.includes(topic.id);
      if (lessonRead && attempts.length === 0) {
        nextPractice.push({ topic, subject });
      }
    }
  }

  return revision[0] ?? nextPractice[0];
}

/**
 * Determines the one justified next action from persisted learner state. It
 * never falls back to a fixed or unstarted topic.
 */
export function deriveContinuation(
  state: ProgressState,
  catalog: StudyCatalog,
): Continuation {
  const session = state.session;

  if (session && !session.completedAt) {
    const entry = findTopicEntry(catalog, session.topicId);
    if (entry) {
      return {
        kind: "topic",
        action: "resume",
        topic: entry.topic,
        subject: entry.subject,
        questionNumber: Math.min(
          session.index + 1,
          entry.topic.questions.length,
        ),
      };
    }
  }

  if (session?.completedAt) {
    const entry = findTopicEntry(catalog, session.topicId);
    if (entry && needsReview(session, entry.topic)) {
      return {
        kind: "topic",
        action: "review",
        topic: entry.topic,
        subject: entry.subject,
      };
    }
  }

  const missing = missingSetup(state, catalog);
  if (missing) return { kind: "setup", missing };

  const recommendation = recommendationFor(
    state,
    relevantSubjects(state, catalog),
  );
  if (recommendation) {
    return {
      kind: "topic",
      action: "practise",
      topic: recommendation.topic,
      subject: recommendation.subject,
    };
  }

  return { kind: "none" };
}
