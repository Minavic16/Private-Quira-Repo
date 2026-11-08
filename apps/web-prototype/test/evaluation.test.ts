import test from "node:test";
import assert from "node:assert/strict";
import {
  correctOption,
  evaluateChoice,
} from "../src/domain/evaluation.ts";
import { findTopic } from "../src/content/fixtures.ts";

const topic = findTopic("math.quadratic-equations");
assert.ok(topic, "fixture topic should exist");
const [question] = topic.questions;
assert.ok(question, "fixture question should exist");

test("a correct choice is graded as correct", () => {
  const result = evaluateChoice(question, question.correctOptionId);

  assert.equal(result.verdict, "correct");
  assert.equal(result.source, "deterministic");
  assert.equal(result.confidence, 1);
  assert.equal(result.message, "Correct.");
  assert.equal(result.explanation, question.explanation);
});

test("a wrong choice is graded as incorrect and keeps the explanation", () => {
  const wrong = question.options.find(
    (option) => option.id !== question.correctOptionId,
  );
  assert.ok(wrong);

  const result = evaluateChoice(question, wrong.id);

  assert.equal(result.verdict, "incorrect");
  assert.equal(result.message, "Not quite.");
  assert.equal(result.explanation, question.explanation);
});

test("a missing or unknown choice is treated as unanswered", () => {
  for (const choice of [null, "not-an-option"]) {
    const result = evaluateChoice(question, choice);
    assert.equal(result.verdict, "unanswered");
    assert.equal(result.message, "Choose an answer before submitting.");
    assert.equal(result.explanation, "");
  }
});

test("the correct option can be resolved for review", () => {
  const option = correctOption(question);
  assert.ok(option);
  assert.equal(option.id, "a");
  assert.equal(option.text, "x = 3 or x = 4");
});
