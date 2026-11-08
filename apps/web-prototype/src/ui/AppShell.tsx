import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import type { Route } from "../app/router.ts";
import type { ExamGoal } from "../content/types.ts";
import {
  IconBook,
  IconChart,
  IconCheck,
  IconChevronDown,
  IconToday,
} from "./icons.tsx";

interface AppShellProps {
  route: Route;
  children: ReactNode;
  focusMode?: boolean;
  mainRef?: RefObject<HTMLElement | null>;
  selectedExams: ExamGoal[];
  activeExamId: string | null;
  onSelectExam: (examId: string) => void;
}

const navItems = [
  { name: "today" as const, label: "Today", path: "/", icon: IconToday },
  { name: "learn" as const, label: "Learn", path: "/learn", icon: IconBook },
  {
    name: "progress" as const,
    label: "Progress",
    path: "/progress",
    icon: IconChart,
  },
];

function isActive(route: Route, name: (typeof navItems)[number]["name"]) {
  if (route.name === name) return true;
  if (name === "today") return route.name === "setup";
  if (name === "learn") {
    return (
      route.name === "subject" ||
      route.name === "lesson" ||
      route.name === "practice" ||
      route.name === "summary"
    );
  }
  return false;
}

interface ExamGoalControlProps {
  selectedExams: ExamGoal[];
  activeExamId: string | null;
  onSelectExam: (examId: string) => void;
}

function ExamGoalControl({
  selectedExams,
  activeExamId,
  onSelectExam,
}: ExamGoalControlProps) {
  const [open, setOpen] = useState(false);
  const controlRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const activeExam =
    selectedExams.find((exam) => exam.id === activeExamId) ??
    selectedExams[0];

  useEffect(() => {
    if (!open) return;

    function handlePointerDown(event: PointerEvent) {
      if (!controlRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      setOpen(false);
      triggerRef.current?.focus();
    }

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  if (!activeExam) {
    return (
      <div className="exam-control">
        <a className="exam-chip exam-chip--link" href="#/setup">
          Set exam
        </a>
      </div>
    );
  }

  return (
    <div className="exam-control" ref={controlRef}>
      <button
        ref={triggerRef}
        type="button"
        className="exam-chip exam-chip--button"
        aria-label={`Current exam goal: ${activeExam.name}`}
        aria-expanded={open}
        aria-controls={open ? "exam-goals-menu" : undefined}
        onClick={() => setOpen((current) => !current)}
      >
        {activeExam.name}
        <IconChevronDown width={12} height={12} />
      </button>

      {open && (
        <div
          id="exam-goals-menu"
          className="exam-menu"
          role="group"
          aria-label="Exam goals"
        >
          {selectedExams.map((exam) => {
            const current = exam.id === activeExam.id;
            return (
              <button
                key={exam.id}
                type="button"
                className="exam-menu__item"
                aria-pressed={current}
                onClick={() => {
                  onSelectExam(exam.id);
                  setOpen(false);
                  triggerRef.current?.focus();
                }}
              >
                <span>{exam.name}</span>
                {current && <IconCheck width={15} height={15} />}
              </button>
            );
          })}
          <a
            className="exam-menu__setup"
            href="#/setup"
            onClick={() => setOpen(false)}
          >
            Study setup
          </a>
        </div>
      )}
    </div>
  );
}

export function AppShell({
  route,
  children,
  focusMode = false,
  mainRef,
  selectedExams,
  activeExamId,
  onSelectExam,
}: AppShellProps) {
  return (
    <div className="app">
      <a
        className="skip-link"
        href="#main"
        onClick={(event) => {
          event.preventDefault();
          const main = document.getElementById("main");
          main?.focus();
          main?.scrollIntoView({ block: "start" });
        }}
      >
        Skip to content
      </a>

      <header className="site-head">
        <div className="site-head__inner">
          <a className="wordmark" href="#/" aria-label="Quira home">
            Quira<span className="wordmark__dot">.</span>
          </a>

          <nav className="top-nav" aria-label="Primary">
            {navItems.map((item) => (
              <a
                key={item.name}
                href={`#${item.path}`}
                className="top-nav__link"
                aria-current={isActive(route, item.name) ? "page" : undefined}
              >
                {item.label}
              </a>
            ))}
          </nav>

          <ExamGoalControl
            selectedExams={selectedExams}
            activeExamId={activeExamId}
            onSelectExam={onSelectExam}
          />
        </div>
      </header>

      <main id="main" className="site-main" tabIndex={-1} ref={mainRef}>
        {children}

        <footer className="site-foot">
          <a href="#/about">About this prototype</a>
        </footer>
      </main>

      {!focusMode && (
        <nav className="tabbar" aria-label="Sections">
          <div className="tabbar__inner">
            {navItems.map((item) => {
              const Icon = item.icon;
              return (
                <a
                  key={item.name}
                  href={`#${item.path}`}
                  className="tabbar__item"
                  aria-current={isActive(route, item.name) ? "page" : undefined}
                >
                  <Icon />
                  <span>{item.label}</span>
                </a>
              );
            })}
          </div>
        </nav>
      )}
    </div>
  );
}
