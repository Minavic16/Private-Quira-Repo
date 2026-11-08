import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { parseHTML } from "linkedom";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const rulesSource = readFileSync(`${ROOT}/onboarding-rules.js`, "utf8");
const appSource = readFileSync(`${ROOT}/app.js`, "utf8");

/*
 * The prototype is plain HTML, so these tests load the real templates and the
 * real app.js into a DOM implementation. They exercise the interaction wiring
 * without a browser; layout, focus and console behaviour still need one.
 */
function boot(page, { exam, subjects, name } = {}) {
  const html = readFileSync(`${ROOT}/${page}`, "utf8").replace(
    /<script[\s\S]*?<\/script>/gi,
    "",
  );
  const { window, document } = parseHTML(html);

  const store = new Map();
  if (exam) store.set("quiraExam", exam);
  if (subjects) store.set("quiraSubjects", JSON.stringify(subjects));
  if (name) store.set("quiraName", name);

  const sessionStorage = {
    getItem: (key) => (store.has(key) ? store.get(key) : null),
    setItem: (key, value) => store.set(key, String(value)),
    removeItem: (key) => store.delete(key),
  };

  window.setTimeout = setTimeout;
  window.clearTimeout = clearTimeout;
  try {
    window.location = { href: "" };
  } catch {
    Object.defineProperty(window, "location", { value: { href: "" }, writable: true });
  }

  const sandbox = { window, document, sessionStorage, console, setTimeout, clearTimeout };
  vm.createContext(sandbox);
  vm.runInContext(rulesSource, sandbox);
  window.QuiraOnboarding = sandbox.QuiraOnboarding;
  vm.runInContext(appSource, sandbox);
  document.dispatchEvent(new window.Event("DOMContentLoaded"));

  return { window, document, sandbox, store };
}

function buttonFor(document, subject) {
  return [...document.querySelectorAll("#subject-list [data-subject]")].find(
    (button) => button.dataset.subject === subject,
  );
}

function click(window, element) {
  element.dispatchEvent(new window.Event("click"));
}

function select(window, document, names) {
  for (const name of names) {
    const button = buttonFor(document, name);
    assert.ok(button, `missing subject button: ${name}`);
    click(window, button);
  }
}

test("initial JAMB state: English locked, three places remaining, Continue disabled", () => {
  const { document } = boot("onboarding.html");

  assert.equal(document.querySelector("#count").textContent, "1 of 4 selected");
  assert.equal(document.querySelector("#remaining").textContent, "Choose 3 more");
  assert.equal(document.querySelector("#continue").disabled, true);
  assert.equal(document.querySelectorAll("#subject-list [data-subject]").length, 22);

  const english = buttonFor(document, "English Language");
  assert.ok(english.classList.contains("selected"));
  assert.equal(english.getAttribute("aria-disabled"), "true");
  assert.equal(english.getAttribute("aria-pressed"), "true");

  const jamb = document.querySelector('[data-exam="jamb"]');
  assert.equal(jamb.classList.contains("active"), true);
  assert.equal(jamb.getAttribute("aria-pressed"), "true");
});

test("JAMB: three optionals enable Continue, a fourth is refused", () => {
  const { window, document } = boot("onboarding.html");

  select(window, document, ["Physics", "Chemistry", "Biology"]);

  assert.equal(document.querySelector("#count").textContent, "4 of 4 selected");
  assert.equal(document.querySelector("#remaining").textContent, "Subject selection complete");
  assert.equal(document.querySelector("#continue").disabled, false);

  click(window, buttonFor(document, "Economics"));

  assert.equal(document.querySelector("#count").textContent, "4 of 4 selected");
  assert.match(document.querySelector("#remaining").textContent, /already have 4 subjects/);
});

test("JAMB: English cannot be deselected; feedback explains why", () => {
  const { window, document } = boot("onboarding.html");

  click(window, buttonFor(document, "English Language"));

  assert.equal(document.querySelector("#count").textContent, "1 of 4 selected");
  assert.equal(
    document.querySelector("#remaining").textContent,
    "English Language is required for JAMB UTME.",
  );
  assert.ok(buttonFor(document, "English Language").classList.contains("selected"));
});

test("switching to WAEC adds Mathematics, preserves optionals and updates the choice", () => {
  const { window, document, sandbox } = boot("onboarding.html");

  select(window, document, ["Physics", "Chemistry", "Biology"]);
  sandbox.selectExam("waec");

  assert.equal(document.querySelector('[data-exam="waec"]').classList.contains("active"), true);
  assert.equal(document.querySelector('[data-exam="jamb"]').classList.contains("active"), false);
  assert.equal(document.querySelector("#count").textContent, "5 of 9 selected");
  assert.equal(document.querySelector("#remaining").textContent, "Choose 4 more");
  assert.equal(document.querySelector("#continue").disabled, true);

  const mathematics = buttonFor(document, "Mathematics");
  assert.ok(mathematics.classList.contains("selected"));
  assert.equal(mathematics.getAttribute("aria-disabled"), "true");
  assert.ok(buttonFor(document, "Physics").classList.contains("selected"));
});

test("WAEC: seven additional subjects enable Continue; a tenth is refused", () => {
  const { window, document } = boot("onboarding.html", { exam: "waec" });

  select(window, document, [
    "Physics",
    "Chemistry",
    "Biology",
    "Economics",
    "Government",
    "Literature in English",
    "Commerce",
  ]);

  assert.equal(document.querySelector("#count").textContent, "9 of 9 selected");
  assert.equal(document.querySelector("#continue").disabled, false);

  click(window, buttonFor(document, "Accounting"));

  assert.equal(document.querySelector("#count").textContent, "9 of 9 selected");
  assert.match(document.querySelector("#remaining").textContent, /already have 9 subjects/);
});

test("reopening onboarding restores the saved exam, name and selection", () => {
  const { document } = boot("onboarding.html", {
    exam: "waec",
    subjects: ["English Language", "Mathematics", "Physics"],
    name: "Ada Obi",
  });

  assert.equal(document.querySelector("#count").textContent, "3 of 9 selected");
  assert.equal(document.querySelector('[data-exam="waec"]').getAttribute("aria-pressed"), "true");
  assert.equal(document.querySelector("#learner-name").value, "Ada Obi");
  assert.ok(buttonFor(document, "Physics").classList.contains("selected"));
});

test("name is optional, sanitised, persisted and Continue navigates home", () => {
  const { window, document, store } = boot("onboarding.html");

  const input = document.querySelector("#learner-name");
  input.value = "  Ada   Obi  ";
  input.dispatchEvent(new window.Event("input"));
  assert.equal(store.get("quiraName"), "Ada Obi");

  select(window, document, ["Physics", "Chemistry", "Biology"]);
  click(window, document.querySelector("#continue"));

  assert.equal(window.location.href, "home.html");
  assert.equal(store.get("quiraExam"), "jamb");
  assert.deepEqual(JSON.parse(store.get("quiraSubjects")), [
    "English Language",
    "Physics",
    "Chemistry",
    "Biology",
  ]);
});

test("Continue does nothing while the selection is incomplete", () => {
  const { window, document } = boot("onboarding.html");

  select(window, document, ["Physics", "Chemistry"]);
  assert.equal(document.querySelector("#continue").disabled, true);

  click(window, document.querySelector("#continue"));

  assert.equal(window.location.href, "");
  assert.equal(document.querySelector("#count").textContent, "3 of 4 selected");
});

test("Continue works with the optional name left empty", () => {
  const { window, document, store } = boot("onboarding.html");

  select(window, document, ["Physics", "Chemistry", "Biology"]);
  click(window, document.querySelector("#continue"));

  assert.equal(window.location.href, "home.html");
  assert.equal(store.has("quiraName"), false);
});

test("profile reflects the saved onboarding values, not hard-coded ones", () => {
  const { document } = boot("profile.html", {
    exam: "waec",
    subjects: [
      "English Language",
      "Mathematics",
      "Physics",
      "Chemistry",
      "Biology",
      "Economics",
      "Government",
      "Literature in English",
      "Commerce",
    ],
    name: "Ada Obi",
  });

  assert.equal(document.querySelector("#profile-name").textContent, "Ada Obi");
  assert.equal(document.querySelector("#profile-avatar").textContent, "A");
  assert.equal(document.querySelector("#profile-exam").textContent, "WAEC SSCE · Student");
  assert.equal(document.querySelector("#profile-exam-preference").textContent, "WAEC SSCE");
  assert.equal(document.querySelector("#profile-subject-count").textContent, "9 selected");
});

test("profile falls back to Learner when the optional name is absent", () => {
  const { document } = boot("profile.html");

  assert.equal(document.querySelector("#profile-name").textContent, "Learner");
  assert.equal(document.querySelector("#profile-avatar").textContent, "L");
  assert.equal(document.querySelector("#profile-exam-preference").textContent, "JAMB UTME");
  assert.equal(document.querySelector("#profile-subject-count").textContent, "1 selected");
});
