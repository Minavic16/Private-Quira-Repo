export type SubjectId = "mathematics" | "english" | "physics";

export interface ExamGoal {
  id: string;
  name: string;
  subjectIds: SubjectId[];
}

export interface QuestionOption {
  id: string;
  text: string;
}

export interface Question {
  id: string;
  topicId: string;
  prompt: string;
  options: QuestionOption[];
  correctOptionId: string;
  explanation: string;
  /** A likely wrong turn, shown after an incorrect attempt. */
  misconception?: string;
}

export interface LessonSection {
  id: string;
  label: string;
  title: string;
  paragraphs: string[];
  example?: {
    title: string;
    lines: string[];
    note?: string;
  };
}

export interface Topic {
  id: string;
  subjectId: SubjectId;
  title: string;
  summary: string;
  level: "Foundation" | "Building";
  minutes: number;
  objectives: string[];
  sections: LessonSection[];
  questions: Question[];
}

export interface Subject {
  id: SubjectId;
  name: string;
  area: string;
  description: string;
  topics: Topic[];
}

export interface StudyCatalog {
  exams: ExamGoal[];
  subjects: Subject[];
}
