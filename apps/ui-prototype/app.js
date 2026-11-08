/*
 * Quira prototype — shared behaviour.
 *
 * Every screen is static HTML. This file wires onboarding to the pure rules
 * in onboarding-rules.js and provides the shared interactions used by the
 * other screens. There are no network calls: the prototype deliberately stays
 * disconnected from the API. Onboarding choices live in sessionStorage only.
 */

const $ = (selector, scope = document) => scope.querySelector(selector);
const $$ = (selector, scope = document) => [...scope.querySelectorAll(selector)];

const STORAGE = {
  get(key) {
    try {
      return sessionStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key, value) {
    try {
      sessionStorage.setItem(key, value);
    } catch {
      /* Private modes may refuse storage; the prototype still works in memory. */
    }
  },
  remove(key) {
    try {
      sessionStorage.removeItem(key);
    } catch {
      /* Ignore unavailable storage. */
    }
  },
};

const rules = typeof window !== "undefined" ? window.QuiraOnboarding : undefined;

let currentExam = "jamb";
let selection = [];
let remainingTimer = null;
let toastTimer = null;

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, (character) => {
    switch (character) {
      case "&":
        return "&amp;";
      case "<":
        return "&lt;";
      case ">":
        return "&gt;";
      case '"':
        return "&quot;";
      default:
        return "&#39;";
    }
  });
}

function readStoredSelection() {
  const raw = STORAGE.get("quiraSubjects");
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function persistOnboarding() {
  STORAGE.set("quiraExam", currentExam);
  STORAGE.set("quiraSubjects", JSON.stringify(selection));
}

function showRemainingMessage(message) {
  const element = $("#remaining");
  if (!element || !rules) return;

  window.clearTimeout(remainingTimer);
  element.textContent = message;

  remainingTimer = window.setTimeout(() => {
    const view = rules.describe(currentExam, selection);
    element.textContent = view.remainingLabel;
  }, 2000);
}

function renderExamChoice() {
  $$(".exam[data-exam]").forEach((button) => {
    const active = button.dataset.exam === currentExam;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  });
}

function renderSubjects({ animateSwap = false } = {}) {
  const list = $("#subject-list");
  if (!list || !rules) return;

  const exam = rules.examConfig(currentExam);

  list.innerHTML = rules
    .listSubjects(currentExam)
    .map((subject) => {
      const selected = selection.includes(subject);
      const required = exam.required.includes(subject);

      return (
        `<button type="button" class="subject ${selected ? "selected" : ""}" ` +
        `data-subject="${escapeHtml(subject)}" aria-pressed="${selected}"` +
        (required ? ' aria-disabled="true"' : "") +
        ">" +
        `<span>${escapeHtml(subject)}${required ? " <small>(Required)</small>" : ""}</span>` +
        `<span class="check" aria-hidden="true">${selected ? "✓" : ""}</span>` +
        "</button>"
      );
    })
    .join("");

  $$("#subject-list [data-subject]").forEach((button) => {
    button.addEventListener("click", () => handleSubject(button.dataset.subject));
  });

  if (animateSwap) {
    list.classList.remove("swap");
    void list.offsetWidth;
    list.classList.add("swap");
  }
}

function renderState({ tick = false } = {}) {
  if (!rules) return;

  const view = rules.describe(currentExam, selection);
  selection = view.selection;

  $("#count").textContent = view.countLabel;
  $("#remaining").textContent = view.remainingLabel;
  $("#continue").disabled = !view.complete;

  if (tick) {
    const pill = $("#count");
    pill.classList.remove("tick");
    void pill.offsetWidth;
    pill.classList.add("tick");
  }
}

function handleSubject(subject) {
  if (!rules) return;

  const exam = rules.examConfig(currentExam);
  const result = rules.toggle(currentExam, selection, subject);

  if (!result.changed) {
    if (result.reason === "required") {
      showRemainingMessage(`${subject} is required for ${exam.label}.`);
    } else if (result.reason === "limit") {
      showRemainingMessage(`You already have ${exam.total} subjects for ${exam.label}.`);
    }
    return;
  }

  selection = result.selection;
  persistOnboarding();
  renderSubjects();
  renderState({ tick: true });
}

function selectExam(examId) {
  if (!rules || !rules.isExam(examId)) return;

  const changed = examId !== currentExam;
  currentExam = examId;
  selection = rules.reconcile(currentExam, selection);
  persistOnboarding();

  const hidden = $("#exam");
  if (hidden) hidden.value = currentExam;

  renderExamChoice();
  renderSubjects({ animateSwap: changed });
  renderState({ tick: changed });
}

function initOnboarding() {
  if (!$("#subject-list") || !rules) return;

  const storedExam = STORAGE.get("quiraExam");
  currentExam = rules.isExam(storedExam) ? storedExam : "jamb";
  selection = rules.reconcile(currentExam, readStoredSelection());
  persistOnboarding();

  const nameInput = $("#learner-name");
  if (nameInput) {
    nameInput.value = rules.sanitizeName(STORAGE.get("quiraName") || "");
    nameInput.addEventListener("input", () => {
      const name = rules.sanitizeName(nameInput.value);
      if (name) STORAGE.set("quiraName", name);
      else STORAGE.remove("quiraName");
    });
  }

  const hidden = $("#exam");
  if (hidden) hidden.value = currentExam;

  renderExamChoice();
  renderSubjects();
  renderState();

  const continueButton = $("#continue");
  if (continueButton) {
    continueButton.addEventListener("click", () => {
      const view = rules.describe(currentExam, selection);
      if (!view.complete) return;

      const name = rules.sanitizeName(nameInput ? nameInput.value : "");
      if (name) STORAGE.set("quiraName", name);
      else STORAGE.remove("quiraName");

      selection = view.selection;
      persistOnboarding();
      window.location.href = "home.html";
    });
  }
}

function initProfile() {
  const nameElement = $("#profile-name");
  if (!nameElement || !rules) return;

  const exam = rules.examConfig(STORAGE.get("quiraExam") || "jamb");
  const name = rules.sanitizeName(STORAGE.get("quiraName") || "");
  const displayName = name || "Learner";

  nameElement.textContent = displayName;

  const avatar = $("#profile-avatar");
  if (avatar) avatar.textContent = displayName.slice(0, 1).toUpperCase();

  const examLine = $("#profile-exam");
  if (examLine) examLine.textContent = `${exam.label} · Student`;

  const examPreference = $("#profile-exam-preference");
  if (examPreference) examPreference.textContent = exam.label;

  const subjectCount = $("#profile-subject-count");
  if (subjectCount) {
    const count = rules.reconcile(exam.id, readStoredSelection()).length;
    subjectCount.textContent = `${count} selected`;
  }
}

document.addEventListener("DOMContentLoaded", () => {
  initOnboarding();
  initProfile();

  $$("[data-toggle]").forEach((button) => {
    button.addEventListener("click", () => button.classList.toggle("selected"));
  });

  $$("[data-toast]").forEach((button) => {
    button.addEventListener("click", () => {
      const toast = $("#toast");
      if (!toast) return;

      toast.textContent = button.dataset.toast;
      toast.hidden = false;

      window.clearTimeout(toastTimer);
      toastTimer = window.setTimeout(() => {
        toast.hidden = true;
      }, 2200);
    });
  });
});
