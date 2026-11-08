import { useEffect, useState } from "react";
import { studyCatalog } from "../content/catalog.ts";
import {
  deriveContinuation,
  type TopicContinuation,
} from "../domain/continuation.ts";
import type { ProgressState } from "../domain/progress.ts";
import { plural } from "./bits.tsx";
import { IconArrow } from "./icons.tsx";

const WELCOME_STORAGE_KEY = "quira.welcome.v1";
let welcomeSeenInMemory: string | null = null;

interface DashboardProps {
  state: ProgressState;
  onStartPractice: (topicId: string) => void;
}

function todayKey(): string {
  const now = new Date();
  return [
    now.getFullYear(),
    String(now.getMonth() + 1).padStart(2, "0"),
    String(now.getDate()).padStart(2, "0"),
  ].join("-");
}

function hasSeenWelcomeToday(): boolean {
  const today = todayKey();
  if (welcomeSeenInMemory === today) return true;
  if (typeof window === "undefined") return true;
  try {
    return window.localStorage.getItem(WELCOME_STORAGE_KEY) === today;
  } catch {
    return false;
  }
}

function markWelcomeSeen(): void {
  const today = todayKey();
  welcomeSeenInMemory = today;
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(WELCOME_STORAGE_KEY, today);
  } catch {
    // The in-memory date still prevents a repeat during this session.
  }
}

function greeting(): string {
  const hour = new Date().getHours();
  if (hour < 12) return "Good morning.";
  if (hour < 17) return "Good afternoon.";
  return "Good evening.";
}

function actionLabel(continuation: TopicContinuation): string {
  switch (continuation.action) {
    case "resume":
      return "Continue studying";
    case "practise":
      return `Practise ${plural(
        continuation.topic.questions.length,
        "question",
      )}`;
    case "review":
      return "Review last session";
  }
}

function actionHref(continuation: TopicContinuation): string {
  switch (continuation.action) {
    case "resume":
      return `#/practice/${continuation.topic.id}`;
    case "practise":
      return "";
    case "review":
      return "#/summary";
  }
}

function setupTitle(missing: "exam" | "subjects" | "both"): string {
  if (missing === "exam") return "Choose your exam";
  if (missing === "subjects") return "Choose your subjects";
  return "Set up your study";
}

function setupAction(missing: "exam" | "subjects" | "both"): string {
  if (missing === "exam") return "Choose exam";
  if (missing === "subjects") return "Choose subjects";
  return "Set up study";
}

export function Dashboard({ state, onStartPractice }: DashboardProps) {
  const [showWelcome] = useState(() => !hasSeenWelcomeToday());

  useEffect(() => {
    if (showWelcome) markWelcomeSeen();
  }, [showWelcome]);

  const continuation = deriveContinuation(state, studyCatalog);
  const completedSession = state.session?.completedAt
    ? state.session
    : undefined;
  const completedTopic = completedSession
    ? studyCatalog.subjects
        .flatMap((subject) => subject.topics)
        .find((topic) => topic.id === completedSession.topicId)
    : undefined;

  return (
    <div
      className={`page page--today${
        continuation.kind === "none" ? " page--today--direct" : ""
      }`}
    >
      <header className="today-head">
        <h1 className="today-title">Today</h1>
        {showWelcome && <p className="today-welcome">{greeting()}</p>}
      </header>

      {continuation.kind === "setup" && (
        <section className="continue" aria-labelledby="continue-title">
          <h2 id="continue-title" className="continue__title">
            {setupTitle(continuation.missing)}
          </h2>
          <div className="continue__actions">
            <a className="btn btn--primary continue__action" href="#/setup">
              {setupAction(continuation.missing)}
              <IconArrow width={18} height={18} />
            </a>
          </div>
        </section>
      )}

      {continuation.kind === "topic" && (
        <section className="continue" aria-labelledby="continue-title">
          <h2 id="continue-title" className="continue__title">
            {continuation.topic.title}
          </h2>
          {continuation.action === "resume" && (
            <p className="continue__detail">
              Question {continuation.questionNumber ?? 1} of{" "}
              {continuation.topic.questions.length}
            </p>
          )}
          <div className="continue__actions">
            {continuation.action === "practise" ? (
              <button
                type="button"
                className="btn btn--primary continue__action"
                onClick={() => onStartPractice(continuation.topic.id)}
              >
                {actionLabel(continuation)}
                <IconArrow width={18} height={18} />
              </button>
            ) : (
              <a
                className="btn btn--primary continue__action"
                href={actionHref(continuation)}
              >
                {actionLabel(continuation)}
                <IconArrow width={18} height={18} />
              </a>
            )}
          </div>
        </section>
      )}

      <section
        className="section subject-discovery"
        aria-labelledby="subjects-title"
      >
        <div className="section-head">
          <h2 id="subjects-title">Study a subject</h2>
        </div>
        <ul className="subject-list">
          {studyCatalog.subjects.map((subject) => (
            <li key={subject.id}>
              <a className="subject-row" href={`#/subject/${subject.id}`}>
                <span className="subject-row__name">{subject.name}</span>
                <IconArrow
                  className="subject-row__arrow"
                  width={18}
                  height={18}
                />
              </a>
            </li>
          ))}
        </ul>
      </section>

      {completedTopic && (
        <section
          className="section progress-teaser"
          aria-labelledby="your-progress-title"
        >
          <div className="section-head">
            <h2 id="your-progress-title">Your progress</h2>
          </div>
          <p className="progress-teaser__topic">{completedTopic.title}</p>
          <a className="text-link" href="#/progress">
            See your progress
            <IconArrow width={16} height={16} />
          </a>
        </section>
      )}
    </div>
  );
}
