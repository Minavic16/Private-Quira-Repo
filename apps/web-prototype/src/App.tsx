import { useEffect, useRef, useState } from "react";
import { evaluateChoice, type EvaluationResult } from "./domain/evaluation.ts";
import {
  advanceSession,
  createEmptyProgress,
  finishSession,
  markLessonComplete,
  recordAttempt,
  setActiveExam,
  setSelectedExams,
  setSelectedSubjects,
  startFreshSession,
  startSession,
  type ProgressState,
} from "./domain/progress.ts";
import type { Question } from "./content/types.ts";
import { studyCatalog } from "./content/catalog.ts";
import { browserProgressStore } from "./storage/progressStore.ts";
import { navigate, useRoute } from "./app/router.ts";
import { About } from "./ui/About.tsx";
import { AppShell } from "./ui/AppShell.tsx";
import { Dashboard } from "./ui/Dashboard.tsx";
import { Learn } from "./ui/Learn.tsx";
import { Lesson } from "./ui/Lesson.tsx";
import { NotFound } from "./ui/NotFound.tsx";
import { Practice } from "./ui/Practice.tsx";
import { ProgressView } from "./ui/ProgressView.tsx";
import { Setup } from "./ui/Setup.tsx";
import { SubjectPage } from "./ui/Subject.tsx";
import { Summary } from "./ui/Summary.tsx";

function now(): string {
  return new Date().toISOString();
}

function newId(): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) {
    return crypto.randomUUID();
  }
  return `id-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

export function App() {
  const [state, setState] = useState<ProgressState>(() =>
    browserProgressStore.load(),
  );
  const route = useRoute();
  const mainRef = useRef<HTMLElement | null>(null);
  const lastRouteRef = useRef<string | null>(null);

  useEffect(() => {
    browserProgressStore.save(state);
  }, [state]);

  useEffect(() => {
    const routeKey = `${route.name}:${route.param ?? ""}`;
    window.scrollTo(0, 0);
    if (lastRouteRef.current !== null && lastRouteRef.current !== routeKey) {
      mainRef.current?.focus({ preventScroll: true });
    }
    lastRouteRef.current = routeKey;
  }, [route.name, route.param]);

  function beginPractice(
    topicId: string,
    options?: { fresh?: boolean },
  ): void {
    const at = now();
    const sessionId = newId();
    setState((previous) =>
      options?.fresh
        ? startFreshSession(previous, topicId, sessionId, at)
        : startSession(previous, topicId, sessionId, at),
    );
    navigate(`/practice/${topicId}`);
  }

  function handleSubmit(
    question: Question,
    optionId: string,
  ): EvaluationResult {
    const result = evaluateChoice(question, optionId);
    setState((previous) =>
      recordAttempt(previous, {
        topicId: question.topicId,
        questionId: question.id,
        optionId,
        correct: result.verdict === "correct",
        at: now(),
        attemptId: newId(),
      }),
    );
    return result;
  }

  function handleAdvance(questionCount: number): void {
    const isLast = state.session
      ? state.session.index >= questionCount - 1
      : false;
    const at = now();
    setState((previous) => advanceSession(previous, questionCount, at));
    if (isLast) {
      setState((previous) => finishSession(previous, at));
      navigate("/summary");
    }
  }

  function handleCompleteLesson(topicId: string): void {
    setState((previous) => markLessonComplete(previous, topicId));
  }

  function handleReset(): void {
    browserProgressStore.clear();
    setState(createEmptyProgress());
    navigate("/");
  }

  function handleToggleExam(examId: string, selected: boolean): void {
    setState((previous) =>
      setSelectedExams(
        previous,
        selected
          ? [...previous.selectedExamIds, examId]
          : previous.selectedExamIds.filter((id) => id !== examId),
      ),
    );
  }

  function handleSelectExam(examId: string): void {
    setState((previous) => setActiveExam(previous, examId));
  }

  function handleToggleSubject(subjectId: string, selected: boolean): void {
    setState((previous) =>
      setSelectedSubjects(
        previous,
        selected
          ? [...previous.selectedSubjectIds, subjectId]
          : previous.selectedSubjectIds.filter((id) => id !== subjectId),
      ),
    );
  }

  const selectedExams = studyCatalog.exams.filter((exam) =>
    state.selectedExamIds.includes(exam.id),
  );
  const focusMode = route.name === "practice";

  return (
    <AppShell
      route={route}
      mainRef={mainRef}
      focusMode={focusMode}
      selectedExams={selectedExams}
      activeExamId={state.activeExamId}
      onSelectExam={handleSelectExam}
    >
      {route.name === "today" && (
        <Dashboard state={state} onStartPractice={beginPractice} />
      )}
      {route.name === "learn" && <Learn />}
      {route.name === "progress" && (
        <ProgressView state={state} onReset={handleReset} />
      )}
      {route.name === "about" && <About />}
      {route.name === "setup" && (
        <Setup
          state={state}
          onToggleExam={handleToggleExam}
          onSetActiveExam={handleSelectExam}
          onToggleSubject={handleToggleSubject}
        />
      )}
      {route.name === "subject" && route.param && (
        <SubjectPage
          subjectId={route.param}
          state={state}
          onStartPractice={beginPractice}
        />
      )}
      {route.name === "lesson" && route.param && (
        <Lesson
          topicId={route.param}
          state={state}
          onComplete={handleCompleteLesson}
          onStartPractice={beginPractice}
        />
      )}
      {route.name === "practice" && route.param && (
        <Practice
          topicId={route.param}
          state={state}
          onSubmit={handleSubmit}
          onAdvance={handleAdvance}
          onStartPractice={beginPractice}
        />
      )}
      {route.name === "summary" && (
        <Summary state={state} onStartPractice={beginPractice} />
      )}
      {route.name === "not-found" && <NotFound />}
    </AppShell>
  );
}
