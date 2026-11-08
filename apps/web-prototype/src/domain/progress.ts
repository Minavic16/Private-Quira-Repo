export const PROGRESS_VERSION = 1 as const;
export const PROGRESS_STORAGE_KEY = "quira.progress.v1";

export interface Attempt {
  id: string;
  topicId: string;
  questionId: string;
  optionId: string;
  correct: boolean;
  /** 1 for the first submission of this question in this session. */
  attemptNumber: number;
  at: string;
}

export interface SessionAnswer {
  questionId: string;
  attempts: number;
  firstTryCorrect: boolean;
  solved: boolean;
  lastSelectedOptionId: string;
  /** Omitted only on snapshots created before this field existed. */
  firstSelectedOptionId?: string;
}

export interface PracticeSession {
  id: string;
  topicId: string;
  startedAt: string;
  index: number;
  answers: SessionAnswer[];
  completedAt?: string;
}

export interface ProgressState {
  version: typeof PROGRESS_VERSION;
  attempts: Attempt[];
  completedLessons: string[];
  session: PracticeSession | null;
  lastTopicId: string | null;
  selectedExamIds: string[];
  activeExamId: string | null;
  selectedSubjectIds: string[];
}

export interface TopicStats {
  attempts: number;
  firstAttempts: number;
  firstCorrect: number;
  accuracy: number | null;
  recentAccuracy: number | null;
  solvedQuestions: number;
  lastPractisedAt: string | null;
}

export interface OverallStats {
  attempts: number;
  firstAttempts: number;
  firstCorrect: number;
  accuracy: number | null;
  activeDays: number;
  lessonsCompleted: number;
  topicsTouched: number;
}

export interface SessionSummary {
  answered: number;
  firstTryCorrect: number;
  solved: number;
  attempts: number;
}

export function createEmptyProgress(): ProgressState {
  return {
    version: PROGRESS_VERSION,
    attempts: [],
    completedLessons: [],
    session: null,
    lastTopicId: null,
    selectedExamIds: [],
    activeExamId: null,
    selectedSubjectIds: [],
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}

function isAttempt(value: unknown): value is Attempt {
  return (
    isRecord(value) &&
    typeof value.id === "string" &&
    typeof value.topicId === "string" &&
    typeof value.questionId === "string" &&
    typeof value.optionId === "string" &&
    typeof value.correct === "boolean" &&
    typeof value.attemptNumber === "number" &&
    typeof value.at === "string"
  );
}

function isSessionAnswer(value: unknown): value is SessionAnswer {
  return (
    isRecord(value) &&
    typeof value.questionId === "string" &&
    typeof value.attempts === "number" &&
    typeof value.firstTryCorrect === "boolean" &&
    typeof value.solved === "boolean" &&
    typeof value.lastSelectedOptionId === "string" &&
    (value.firstSelectedOptionId === undefined ||
      typeof value.firstSelectedOptionId === "string")
  );
}

function isPracticeSession(value: unknown): value is PracticeSession {
  return (
    isRecord(value) &&
    typeof value.id === "string" &&
    typeof value.topicId === "string" &&
    typeof value.startedAt === "string" &&
    typeof value.index === "number" &&
    Array.isArray(value.answers) &&
    value.answers.every(isSessionAnswer) &&
    (value.completedAt === undefined || typeof value.completedAt === "string")
  );
}

/**
 * Defensive load. A malformed or future-version snapshot is treated as empty
 * rather than partially trusted; the browser adapter keeps the raw value aside.
 */
export function parseProgress(raw: string | null): ProgressState {
  if (!raw) return createEmptyProgress();

  try {
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed)) return createEmptyProgress();
    if (parsed.version !== PROGRESS_VERSION) return createEmptyProgress();
    if (!Array.isArray(parsed.attempts) || !parsed.attempts.every(isAttempt)) {
      return createEmptyProgress();
    }
    if (!isStringArray(parsed.completedLessons)) return createEmptyProgress();
    if (parsed.session !== null && !isPracticeSession(parsed.session)) {
      return createEmptyProgress();
    }
    if (parsed.lastTopicId !== null && typeof parsed.lastTopicId !== "string") {
      return createEmptyProgress();
    }

    const selectedExamIds =
      parsed.selectedExamIds === undefined
        ? []
        : isStringArray(parsed.selectedExamIds)
          ? [...new Set(parsed.selectedExamIds)]
          : null;
    if (selectedExamIds === null) return createEmptyProgress();

    const selectedSubjectIds =
      parsed.selectedSubjectIds === undefined
        ? []
        : isStringArray(parsed.selectedSubjectIds)
          ? [...new Set(parsed.selectedSubjectIds)]
          : null;
    if (selectedSubjectIds === null) return createEmptyProgress();

    const activeExamId =
      typeof parsed.activeExamId === "string" &&
      selectedExamIds.includes(parsed.activeExamId)
        ? parsed.activeExamId
        : selectedExamIds[0] ?? null;

    return {
      version: PROGRESS_VERSION,
      attempts: parsed.attempts,
      completedLessons: parsed.completedLessons,
      session: parsed.session,
      lastTopicId: parsed.lastTopicId,
      selectedExamIds,
      activeExamId,
      selectedSubjectIds,
    };
  } catch {
    return createEmptyProgress();
  }
}

export function serializeProgress(state: ProgressState): string {
  return JSON.stringify(state);
}

export function startSession(
  state: ProgressState,
  topicId: string,
  sessionId: string,
  at: string,
): ProgressState {
  if (
    state.session &&
    state.session.topicId === topicId &&
    !state.session.completedAt
  ) {
    return { ...state, lastTopicId: topicId };
  }

  return {
    ...state,
    lastTopicId: topicId,
    session: {
      id: sessionId,
      topicId,
      startedAt: at,
      index: 0,
      answers: [],
    },
  };
}

export function startFreshSession(
  state: ProgressState,
  topicId: string,
  sessionId: string,
  at: string,
): ProgressState {
  return {
    ...state,
    lastTopicId: topicId,
    session: {
      id: sessionId,
      topicId,
      startedAt: at,
      index: 0,
      answers: [],
    },
  };
}

export interface AttemptInput {
  topicId: string;
  questionId: string;
  optionId: string;
  correct: boolean;
  at: string;
  attemptId: string;
}

export function recordAttempt(
  state: ProgressState,
  input: AttemptInput,
): ProgressState {
  const session = state.session;
  if (!session || session.topicId !== input.topicId || session.completedAt) {
    return state;
  }

  const existing = session.answers.find(
    (answer) => answer.questionId === input.questionId,
  );
  const attemptNumber = (existing?.attempts ?? 0) + 1;
  const nextAnswer: SessionAnswer = {
    questionId: input.questionId,
    attempts: attemptNumber,
    firstTryCorrect: existing
      ? existing.firstTryCorrect
      : input.correct,
    solved: input.correct,
    lastSelectedOptionId: input.optionId,
    firstSelectedOptionId: existing
      ? existing.firstSelectedOptionId ?? existing.lastSelectedOptionId
      : input.optionId,
  };

  const answers = existing
    ? session.answers.map((answer) =>
        answer.questionId === input.questionId ? nextAnswer : answer,
      )
    : [...session.answers, nextAnswer];

  return {
    ...state,
    attempts: [
      ...state.attempts,
      {
        id: input.attemptId,
        topicId: input.topicId,
        questionId: input.questionId,
        optionId: input.optionId,
        correct: input.correct,
        attemptNumber,
        at: input.at,
      },
    ],
    session: { ...session, answers },
  };
}

export function advanceSession(
  state: ProgressState,
  questionCount: number,
  at: string,
): ProgressState {
  const session = state.session;
  if (!session || session.completedAt) return state;

  const nextIndex = session.index + 1;
  if (nextIndex >= questionCount) {
    return {
      ...state,
      session: { ...session, index: questionCount, completedAt: at },
    };
  }

  return { ...state, session: { ...session, index: nextIndex } };
}

export function finishSession(
  state: ProgressState,
  at: string,
): ProgressState {
  const session = state.session;
  if (!session || session.completedAt) return state;
  return { ...state, session: { ...session, completedAt: at } };
}

export function markLessonComplete(
  state: ProgressState,
  topicId: string,
): ProgressState {
  if (state.completedLessons.includes(topicId)) {
    return { ...state, lastTopicId: topicId };
  }
  return {
    ...state,
    lastTopicId: topicId,
    completedLessons: [...state.completedLessons, topicId],
  };
}

export function setLastTopic(
  state: ProgressState,
  topicId: string,
): ProgressState {
  return { ...state, lastTopicId: topicId };
}

export function setSelectedExams(
  state: ProgressState,
  examIds: string[],
): ProgressState {
  const selectedExamIds = [...new Set(examIds.filter(Boolean))];
  const activeExamId =
    state.activeExamId && selectedExamIds.includes(state.activeExamId)
      ? state.activeExamId
      : selectedExamIds[0] ?? null;

  return { ...state, selectedExamIds, activeExamId };
}

export function setActiveExam(
  state: ProgressState,
  examId: string | null,
): ProgressState {
  if (examId === null) return { ...state, activeExamId: null };
  if (!state.selectedExamIds.includes(examId)) return state;
  return { ...state, activeExamId: examId };
}

export function setSelectedSubjects(
  state: ProgressState,
  subjectIds: string[],
): ProgressState {
  return {
    ...state,
    selectedSubjectIds: [...new Set(subjectIds.filter(Boolean))],
  };
}

export function resetProgress(): ProgressState {
  return createEmptyProgress();
}

export function isSessionActive(session: PracticeSession | null): boolean {
  return Boolean(session && !session.completedAt);
}

export function topicStats(
  state: ProgressState,
  topicId: string,
): TopicStats {
  const attempts = state.attempts.filter(
    (attempt) => attempt.topicId === topicId,
  );
  const firstAttempts = attempts.filter(
    (attempt) => attempt.attemptNumber === 1,
  );
  const firstCorrect = firstAttempts.filter((attempt) => attempt.correct).length;
  const recent = firstAttempts.slice(-8);

  return {
    attempts: attempts.length,
    firstAttempts: firstAttempts.length,
    firstCorrect,
    accuracy: firstAttempts.length
      ? firstCorrect / firstAttempts.length
      : null,
    recentAccuracy: recent.length
      ? recent.filter((attempt) => attempt.correct).length / recent.length
      : null,
    solvedQuestions: new Set(
      attempts.filter((attempt) => attempt.correct).map((a) => a.questionId),
    ).size,
    lastPractisedAt: attempts.at(-1)?.at ?? null,
  };
}

export function overallStats(state: ProgressState): OverallStats {
  const firstAttempts = state.attempts.filter(
    (attempt) => attempt.attemptNumber === 1,
  );
  const firstCorrect = firstAttempts.filter((attempt) => attempt.correct).length;

  return {
    attempts: state.attempts.length,
    firstAttempts: firstAttempts.length,
    firstCorrect,
    accuracy: firstAttempts.length ? firstCorrect / firstAttempts.length : null,
    activeDays: new Set(
      state.attempts.map((attempt) => attempt.at.slice(0, 10)),
    ).size,
    lessonsCompleted: state.completedLessons.length,
    topicsTouched: new Set(state.attempts.map((attempt) => attempt.topicId))
      .size,
  };
}

export function sessionSummary(session: PracticeSession): SessionSummary {
  return {
    answered: session.answers.length,
    firstTryCorrect: session.answers.filter((a) => a.firstTryCorrect).length,
    solved: session.answers.filter((a) => a.solved).length,
    attempts: session.answers.reduce((total, a) => total + a.attempts, 0),
  };
}
