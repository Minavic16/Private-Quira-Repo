import { subjects } from "../content/fixtures.ts";
import { PageHead } from "./bits.tsx";
import { IconArrow } from "./icons.tsx";

export function Learn() {
  return (
    <div className="page page--narrow">
      <PageHead
        eyebrow="Curriculum"
        title="Learn"
        lede="Choose a subject to study."
      />

      <ul className="subject-list subject-list--learn">
        {subjects.map((subject) => (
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
    </div>
  );
}
