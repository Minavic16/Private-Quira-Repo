import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pages = readdirSync(ROOT)
  .filter((name) => name.endsWith(".html"))
  .sort();

test("the prototype ships every screen in the supplied package", () => {
  const expected = [
    "home.html",
    "learn.html",
    "lesson.html",
    "onboarding.html",
    "profile.html",
    "progress.html",
    "subject.html",
  ];

  assert.deepEqual(pages, expected);
});

test("local links and assets resolve", () => {
  for (const page of pages) {
    const html = readFileSync(join(ROOT, page), "utf8");

    for (const match of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
      const target = match[1];
      if (/^(https?:|#|mailto:|data:)/.test(target)) continue;

      const path = target.split("?")[0].split("#")[0];
      assert.ok(existsSync(join(ROOT, path)), `${page} references missing "${target}"`);
    }
  }
});

test("onboarding loads the pure rules module before the UI glue", () => {
  const html = readFileSync(join(ROOT, "onboarding.html"), "utf8");
  const rulesAt = html.indexOf('src="onboarding-rules.js"');
  const appAt = html.indexOf('src="app.js"');

  assert.ok(rulesAt >= 0, "onboarding-rules.js is not loaded");
  assert.ok(appAt > rulesAt, "app.js must load after onboarding-rules.js");
});

test("app.js selectors exist in the templates they drive", () => {
  const onboarding = readFileSync(join(ROOT, "onboarding.html"), "utf8");
  const profile = readFileSync(join(ROOT, "profile.html"), "utf8");
  const app = readFileSync(join(ROOT, "app.js"), "utf8");

  for (const id of ["learner-name", "subject-list", "remaining", "count", "continue", "exam"]) {
    assert.ok(onboarding.includes(`id="${id}"`), `onboarding.html is missing #${id}`);
  }
  for (const id of [
    "profile-name",
    "profile-avatar",
    "profile-exam",
    "profile-exam-preference",
    "profile-subject-count",
  ]) {
    assert.ok(profile.includes(`id="${id}"`), `profile.html is missing #${id}`);
  }

  assert.ok(onboarding.includes('data-exam="jamb"'));
  assert.ok(onboarding.includes('data-exam="waec"'));
  assert.ok(onboarding.includes('aria-live="polite"'));
  assert.ok(app.includes('aria-pressed'));

  for (const page of pages) {
    const html = readFileSync(join(ROOT, page), "utf8");
    if (html.includes("data-toast=")) {
      assert.ok(html.includes('id="toast"'), `${page} uses toasts but has no #toast`);
    }
  }
});

test("learner-facing pages avoid internal educational-engineering concepts", () => {
  const banned = [
    "cdg",
    "knowledge component",
    "knowledge-component",
    "evidence record",
    "misconception code",
    "ai confidence",
    "mastery",
  ];

  for (const page of pages) {
    const html = readFileSync(join(ROOT, page), "utf8");
    const text = html
      .replace(/<script[\s\S]*?<\/script>/gi, " ")
      .replace(/<style[\s\S]*?<\/style>/gi, " ")
      .replace(/<[^>]+>/g, " ")
      .toLowerCase();

    for (const term of banned) {
      assert.equal(text.includes(term), false, `${page} exposes "${term}"`);
    }
  }
});
