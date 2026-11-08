import type { Question } from "../content/types.ts";

export type Verdict = "correct" | "incorrect" | "unanswered";

/**
 * The narrow evaluator boundary for this slice. Grading is deterministic and
 * local. A future AI evaluator can implement the same result shape, but this
 * prototype must never present simulated grading as AI grading.
 */
export interface EvaluationResult {
  questionId: string;
  verdict: Verdict;
  source: "deterministic";
  confidence: number;
  message: string;
  explanation: string;
}

export function evaluateChoice(
  question: Question,
  selectedOptionId: string | null,
): EvaluationResult {
  const selected = question.options.find(
    (option) => option.id === selectedOptionId,
  );

  if (!selected) {
    return {
      questionId: question.id,
      verdict: "unanswered",
      source: "deterministic",
      confidence: 1,
      message: "Choose an answer before submitting.",
      explanation: "",
    };
  }

  const correct = selected.id === question.correctOptionId;

  return {
    questionId: question.id,
    verdict: correct ? "correct" : "incorrect",
    source: "deterministic",
    confidence: 1,
    message: correct ? "Correct." : "Not quite.",
    explanation: question.explanation,
  };
}

export function correctOption(question: Question) {
  return question.options.find(
    (option) => option.id === question.correctOptionId,
  );
}
