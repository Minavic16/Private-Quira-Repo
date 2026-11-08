/*
 * Quira onboarding rules.
 *
 * DOM-free and side-effect free so the same behaviour can be exercised by
 * tests now and mirrored by the Flutter production client later.
 *
 * This is a prototype subject catalogue, not a verified JAMB/WAEC
 * subject-combination or eligibility catalogue.
 */
(function (globalScope, factory) {
  const rules = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = rules;
  } else {
    globalScope.QuiraOnboarding = rules;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const SUBJECTS = Object.freeze([
    "Mathematics",
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
    "Commerce",
    "Accounting",
    "Geography",
    "Agricultural Science",
    "Computer Studies",
    "History",
    "Civic Education",
    "Further Mathematics",
    "Christian Religious Studies",
    "Islamic Studies",
    "French",
    "Visual Arts",
    "Music",
    "Home Economics",
  ]);

  const EXAMINATIONS = Object.freeze({
    jamb: Object.freeze({
      id: "jamb",
      label: "JAMB UTME",
      required: Object.freeze(["English Language"]),
      total: 4,
    }),
    waec: Object.freeze({
      id: "waec",
      label: "WAEC SSCE",
      required: Object.freeze(["English Language", "Mathematics"]),
      total: 9,
    }),
  });

  const REQUIRED_NAMES = Object.freeze(["English Language", "Mathematics"]);

  function isExam(examId) {
    return typeof examId === "string" && Object.prototype.hasOwnProperty.call(EXAMINATIONS, examId);
  }

  function examConfig(examId) {
    return isExam(examId) ? EXAMINATIONS[examId] : EXAMINATIONS.jamb;
  }

  function isSubject(subject) {
    return SUBJECTS.includes(subject) || REQUIRED_NAMES.includes(subject);
  }

  /**
   * The visible order: compulsory subjects first, then the catalogue without
   * duplicates. Each subject appears exactly once.
   */
  function listSubjects(examId) {
    const exam = examConfig(examId);
    return exam.required.concat(SUBJECTS.filter((subject) => !exam.required.includes(subject)));
  }

  /**
   * Forces compulsory subjects, drops duplicates/unknown values, preserves
   * compatible optional choices in order and never exceeds the exam total.
   */
  function reconcile(examId, previous) {
    const exam = examConfig(examId);
    const selection = exam.required.slice();
    const prior = Array.isArray(previous) ? previous : [];

    for (const subject of prior) {
      if (selection.length >= exam.total) break;
      if (!isSubject(subject)) continue;
      if (selection.includes(subject)) continue;
      selection.push(subject);
    }

    return selection;
  }

  /**
   * Returns the next selection plus why it changed (or did not):
   * "added", "removed", "required", "limit" or "unknown".
   */
  function toggle(examId, selected, subject) {
    const exam = examConfig(examId);
    const current = reconcile(examId, selected);

    if (exam.required.includes(subject)) {
      return { selection: current, changed: false, reason: "required" };
    }
    if (!isSubject(subject)) {
      return { selection: current, changed: false, reason: "unknown" };
    }
    if (current.includes(subject)) {
      return {
        selection: current.filter((item) => item !== subject),
        changed: true,
        reason: "removed",
      };
    }
    if (current.length >= exam.total) {
      return { selection: current, changed: false, reason: "limit" };
    }

    return { selection: current.concat(subject), changed: true, reason: "added" };
  }

  /** Everything the interface needs to render one onboarding state. */
  function describe(examId, selected) {
    const exam = examConfig(examId);
    const selection = reconcile(examId, selected);
    const count = selection.length;
    const total = exam.total;
    const remaining = Math.max(total - count, 0);

    return {
      exam,
      selection,
      count,
      total,
      remaining,
      complete: count === total,
      countLabel: `${count} of ${total} selected`,
      remainingLabel:
        remaining === 0 ? "Subject selection complete" : `Choose ${remaining} more`,
    };
  }

  function sanitizeName(value) {
    if (typeof value !== "string") return "";
    return value.replace(/\s+/g, " ").trim().slice(0, 80);
  }

  return Object.freeze({
    exams: EXAMINATIONS,
    subjects: SUBJECTS,
    isExam,
    examConfig,
    isSubject,
    listSubjects,
    reconcile,
    toggle,
    describe,
    sanitizeName,
  });
});
