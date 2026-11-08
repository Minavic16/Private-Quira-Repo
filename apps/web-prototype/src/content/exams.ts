import type { ExamGoal } from "./types.ts";

/**
 * Sample exam catalog. These are prototype goals, not a claim that the
 * syllabus mappings are complete or official. Replace this module with
 * downloaded exam metadata when the production catalog exists.
 */
export const examGoals: ExamGoal[] = [
  {
    id: "jamb-utme",
    name: "JAMB UTME",
    subjectIds: ["mathematics", "english", "physics"],
  },
  {
    id: "waec",
    name: "WAEC",
    subjectIds: ["mathematics", "english", "physics"],
  },
];

export function findExamGoal(id: string | null): ExamGoal | undefined {
  if (!id) return undefined;
  return examGoals.find((goal) => goal.id === id);
}
