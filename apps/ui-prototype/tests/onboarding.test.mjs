import assert from "node:assert/strict";
import test from "node:test";

import rules from "../onboarding-rules.js";

const {
  describe,
  examConfig,
  isExam,
  listSubjects,
  reconcile,
  sanitizeName,
  subjects,
  toggle,
} = rules;

function choose(exam, names, start = []) {
  return names.reduce((selection, name) => {
    const result = toggle(exam, selection, name);
    assert.equal(result.changed, true, `${name} should be selectable for ${exam}`);
    return result.selection;
  }, reconcile(exam, start));
}

test("JAMB starts with English Language and three places remaining", () => {
  const view = describe("jamb", []);

  assert.deepEqual(view.selection, ["English Language"]);
  assert.equal(view.total, 4);
  assert.equal(view.count, 1);
  assert.equal(view.remaining, 3);
  assert.equal(view.complete, false);
  assert.equal(view.countLabel, "1 of 4 selected");
  assert.equal(view.remainingLabel, "Choose 3 more");
});

test("JAMB accepts exactly three additional subjects", () => {
  const selection = choose("jamb", ["Physics", "Chemistry", "Biology"]);

  assert.deepEqual(selection, ["English Language", "Physics", "Chemistry", "Biology"]);

  const view = describe("jamb", selection);
  assert.equal(view.count, 4);
  assert.equal(view.remaining, 0);
  assert.equal(view.complete, true);
  assert.equal(view.remainingLabel, "Subject selection complete");
});

test("JAMB refuses a fifth subject at the limit", () => {
  const selection = choose("jamb", ["Physics", "Chemistry", "Biology"]);
  const result = toggle("jamb", selection, "Economics");

  assert.equal(result.changed, false);
  assert.equal(result.reason, "limit");
  assert.deepEqual(result.selection, selection);
});

test("JAMB compulsory English cannot be deselected", () => {
  const result = toggle("jamb", ["English Language", "Physics"], "English Language");

  assert.equal(result.changed, false);
  assert.equal(result.reason, "required");
  assert.equal(result.selection.includes("English Language"), true);
});

test("WAEC starts with English Language and Mathematics", () => {
  const view = describe("waec", []);

  assert.deepEqual(view.selection, ["English Language", "Mathematics"]);
  assert.equal(view.total, 9);
  assert.equal(view.remaining, 7);
  assert.equal(view.complete, false);
  assert.equal(view.countLabel, "2 of 9 selected");
});

test("WAEC accepts exactly seven additional subjects", () => {
  const selection = choose("waec", [
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
    "Commerce",
  ]);

  assert.equal(selection.length, 9);
  assert.deepEqual(selection.slice(0, 2), ["English Language", "Mathematics"]);

  const view = describe("waec", selection);
  assert.equal(view.complete, true);
  assert.equal(view.remainingLabel, "Subject selection complete");
});

test("WAEC refuses an eighth additional subject (tenth total)", () => {
  const selection = choose("waec", [
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
    "Commerce",
  ]);
  const result = toggle("waec", selection, "Accounting");

  assert.equal(result.changed, false);
  assert.equal(result.reason, "limit");
  assert.equal(result.selection.length, 9);
});

test("WAEC compulsory subjects cannot be deselected", () => {
  for (const subject of ["English Language", "Mathematics"]) {
    const result = toggle("waec", [], subject);
    assert.equal(result.changed, false, `${subject} must stay locked`);
    assert.equal(result.reason, "required");
  }
});

test("Continue state follows the required total for both examinations", () => {
  const jambThree = choose("jamb", ["Physics", "Chemistry"]);
  assert.equal(describe("jamb", jambThree).complete, false);

  const jambFour = toggle("jamb", jambThree, "Biology");
  assert.equal(describe("jamb", jambFour.selection).complete, true);

  const waecEight = choose("waec", [
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
  ]);
  assert.equal(describe("waec", waecEight).complete, false);

  const waecNine = toggle("waec", waecEight, "Commerce");
  assert.equal(describe("waec", waecNine.selection).complete, true);
});

test("switching JAMB to WAEC preserves compatible optional subjects", () => {
  const jamb = choose("jamb", ["Physics", "Chemistry", "Biology"]);
  const waec = reconcile("waec", jamb);

  assert.deepEqual(waec, [
    "English Language",
    "Mathematics",
    "Physics",
    "Chemistry",
    "Biology",
  ]);
  assert.equal(describe("waec", waec).remaining, 4);
});

test("switching WAEC to JAMB trims to four while keeping valid subjects", () => {
  const waec = choose("waec", [
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
    "Commerce",
  ]);
  const jamb = reconcile("jamb", waec);

  assert.deepEqual(jamb, ["English Language", "Mathematics", "Physics", "Chemistry"]);
  assert.equal(jamb.length, 4);
  assert.equal(describe("jamb", jamb).complete, true);
});

test("reconciliation removes duplicates and unknown subjects", () => {
  const selection = reconcile("waec", [
    "Physics",
    "Physics",
    "English Language",
    "Mathematics",
    "Physics",
    "Astrology",
  ]);

  assert.deepEqual(selection, ["English Language", "Mathematics", "Physics"]);
});

test("reconciliation caps untrusted storage at the examination total", () => {
  const selection = reconcile("jamb", subjects.slice(0, 15));

  assert.equal(selection.length, 4);
  assert.deepEqual(selection, ["English Language", "Mathematics", "Physics", "Chemistry"]);
});

test("the visible subject list is unique and starts with compulsory subjects", () => {
  for (const examId of ["jamb", "waec"]) {
    const exam = examConfig(examId);
    const names = listSubjects(examId);

    assert.equal(names.length, 22);
    assert.equal(new Set(names).size, names.length, `${examId} has duplicates`);
    assert.deepEqual(names.slice(0, exam.required.length), [...exam.required]);

    for (const subject of subjects) {
      assert.ok(names.includes(subject), `${subject} missing from ${examId}`);
    }
  }
});

test("name sanitising tolerates missing, empty and padded values", () => {
  assert.equal(sanitizeName(null), "");
  assert.equal(sanitizeName(undefined), "");
  assert.equal(sanitizeName(""), "");
  assert.equal(sanitizeName("   "), "");
  assert.equal(sanitizeName("  Ada   Obi  "), "Ada Obi");
  assert.equal(sanitizeName("x".repeat(200)).length, 80);
});

test("unknown examination identifiers are rejected", () => {
  assert.equal(isExam("jamb"), true);
  assert.equal(isExam("waec"), true);
  assert.equal(isExam("neco"), false);
  assert.equal(isExam(""), false);
  assert.equal(isExam(null), false);
  assert.equal(examConfig("neco").id, "jamb");
});
