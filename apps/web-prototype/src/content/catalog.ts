import { examGoals, findExamGoal } from "./exams.ts";
import {
  findSubject,
  findSubjectForTopic,
  findTopic,
  subjects,
} from "./fixtures.ts";
import type { StudyCatalog } from "./types.ts";

/**
 * The single boundary between sample catalog fixtures and the rest of the UI.
 * When real content arrives, replace this implementation without changing the
 * learner-state or continuation logic.
 */
export const studyCatalog: StudyCatalog = {
  exams: examGoals,
  subjects,
};

export { findExamGoal, findSubject, findSubjectForTopic, findTopic };
