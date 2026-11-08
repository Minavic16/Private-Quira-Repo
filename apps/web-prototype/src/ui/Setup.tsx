import { studyCatalog } from "../content/catalog.ts";
import type { ProgressState } from "../domain/progress.ts";
import { PageHead } from "./bits.tsx";
import { IconArrow, IconCheck } from "./icons.tsx";

interface SetupProps {
  state: ProgressState;
  onToggleExam: (examId: string, selected: boolean) => void;
  onSetActiveExam: (examId: string) => void;
  onToggleSubject: (subjectId: string, selected: boolean) => void;
}

export function Setup({
  state,
  onToggleExam,
  onSetActiveExam,
  onToggleSubject,
}: SetupProps) {
  const selectedExams = studyCatalog.exams.filter((exam) =>
    state.selectedExamIds.includes(exam.id),
  );

  return (
    <div className="page page--narrow page--setup">
      <PageHead eyebrow="Your plan" title="Study setup" />

      <section className="section" aria-labelledby="setup-exams-title">
        <div className="section-head">
          <h2 id="setup-exams-title">Exam goals</h2>
        </div>

        <ul className="choice-list">
          {studyCatalog.exams.map((exam) => {
            const checked = state.selectedExamIds.includes(exam.id);
            return (
              <li key={exam.id}>
                <label className="choice">
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={(event) =>
                      onToggleExam(exam.id, event.target.checked)
                    }
                  />
                  <span className="choice__box" aria-hidden="true">
                    <IconCheck width={14} height={14} />
                  </span>
                  <span className="choice__name">{exam.name}</span>
                </label>
              </li>
            );
          })}
        </ul>

        {selectedExams.length > 1 && (
          <div className="setup-active">
            <label className="label" htmlFor="active-exam">
              Active goal
            </label>
            <select
              id="active-exam"
              className="setup-select"
              value={state.activeExamId ?? ""}
              onChange={(event) => onSetActiveExam(event.target.value)}
            >
              {selectedExams.map((exam) => (
                <option key={exam.id} value={exam.id}>
                  {exam.name}
                </option>
              ))}
            </select>
          </div>
        )}
      </section>

      <section className="section" aria-labelledby="setup-subjects-title">
        <div className="section-head">
          <h2 id="setup-subjects-title">Subjects</h2>
        </div>

        <ul className="choice-list">
          {studyCatalog.subjects.map((subject) => {
            const checked = state.selectedSubjectIds.includes(subject.id);
            return (
              <li key={subject.id}>
                <label className="choice">
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={(event) =>
                      onToggleSubject(subject.id, event.target.checked)
                    }
                  />
                  <span className="choice__box" aria-hidden="true">
                    <IconCheck width={14} height={14} />
                  </span>
                  <span className="choice__name">{subject.name}</span>
                </label>
              </li>
            );
          })}
        </ul>
      </section>

      <div className="setup-actions">
        <a className="btn btn--primary" href="#/">
          Done
          <IconArrow width={18} height={18} />
        </a>
      </div>
    </div>
  );
}
