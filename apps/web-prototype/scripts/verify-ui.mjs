import assert from "node:assert/strict";
import { mkdir, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";

process.env.PLAYWRIGHT_BROWSERS_PATH ??=
  `${process.env.HOME ?? "/root"}/.cache/ms-playwright`;
if (process.platform === "android") {
  process.env.PLAYWRIGHT_HOST_PLATFORM_OVERRIDE ??= "ubuntu24.04-arm64";
}

const { chromium } = await import("playwright-core");

const BASE = process.env.QUIRA_URL ?? "http://127.0.0.1:4173";
const CHROME =
  process.env.CHROME_PATH ??
  "/root/.cache/ms-playwright/chromium-1187/chrome-linux/chrome";
const OUT = fileURLToPath(new URL("../screenshots/", import.meta.url));

const failures = [];
let step = 0;

function log(message) {
  step += 1;
  console.log(`${String(step).padStart(2, "0")}. ${message}`);
}

function normalize(value) {
  return value.replace(/\s+/g, " ").trim();
}

await rm(OUT, { recursive: true, force: true });
await mkdir(OUT, { recursive: true });

const browser = await chromium.launch({
  executablePath: CHROME,
  headless: true,
  args: ["--no-sandbox", "--disable-dev-shm-usage", "--disable-gpu"],
});

const context = await browser.newContext({
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 1,
  isMobile: true,
  hasTouch: true,
  locale: "en-NG",
  reducedMotion: "reduce",
});

const page = await context.newPage();
const consoleErrors = [];

page.on("console", (message) => {
  if (message.type() === "error") consoleErrors.push(message.text());
});
page.on("pageerror", (error) => {
  consoleErrors.push(`pageerror: ${error.message}`);
});
page.on("requestfailed", (request) => {
  consoleErrors.push(
    `requestfailed: ${request.url()} (${request.failure()?.errorText ?? "unknown"})`,
  );
});

async function settle() {
  await page.evaluate(
    () =>
      new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(resolve)),
      ),
  );
  await page.evaluate(() => document.fonts.ready);
}

async function shot(name, fullPage = false, top = true) {
  if (top) await page.evaluate(() => window.scrollTo(0, 0));
  let screenshotStyle = null;
  if (fullPage) {
    screenshotStyle = await page.addStyleTag({
      content: `
        .site-head { position: static !important; }
        .tabbar { display: none !important; }
        .skip-link { display: none !important; }
      `,
    });
    await settle();
  }
  await settle();
  await page.screenshot({
    path: `${OUT}/${name}.png`,
    fullPage,
    animations: "disabled",
  });
  if (screenshotStyle) await screenshotStyle.evaluate((node) => node.remove());
  log(`captured ${name}.png`);
}

async function assertNoOverflow(label) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    bodyScrollWidth: document.body.scrollWidth,
    innerWidth: window.innerWidth,
  }));
  assert.ok(
    metrics.scrollWidth <= metrics.innerWidth,
    `${label}: document overflows horizontally (${metrics.scrollWidth}px > ${metrics.innerWidth}px)`,
  );
  assert.ok(
    metrics.bodyScrollWidth <= metrics.innerWidth,
    `${label}: body overflows horizontally (${metrics.bodyScrollWidth}px > ${metrics.innerWidth}px)`,
  );
}

async function resize(width, height) {
  await page.setViewportSize({ width, height });
  await settle();
}

async function go(hash) {
  await page.goto(`${BASE}/${hash}`, { waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  await settle();
}

async function option(text) {
  const node = page.locator(".options").getByText(text, { exact: true });
  assert.equal(await node.count(), 1, `expected one option matching “${text}”`);
  await node.click();
}

async function feedbackTitle() {
  await page.locator(".feedback").waitFor();
  return normalize(await page.locator(".feedback__title").innerText());
}

async function summaryValue(label) {
  const block = page.locator(".summary-stats > div", { hasText: label });
  assert.equal(await block.count(), 1, `summary stat “${label}”`);
  return normalize(await block.locator("dd").innerText());
}

async function progressValue(label) {
  const block = page.locator(".stat-grid > div", { hasText: label });
  assert.equal(await block.count(), 1, `progress stat “${label}”`);
  return normalize(await block.locator("dd").innerText());
}

try {
  log(`opening ${BASE}`);
  await page.goto(`${BASE}/`, { waitUntil: "networkidle" });
  await page.evaluate(() => localStorage.clear());
  await page.reload({ waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  await settle();

  assert.equal(
    normalize(await page.locator("h1").innerText()),
    "Today",
  );
  assert.equal(await page.locator(".top-nav").isVisible(), false);
  assert.equal(await page.locator(".tabbar").isVisible(), true);
  assert.equal(await page.locator(".page--today .btn--primary").count(), 1);
  assert.equal(await page.locator(".continue .label").count(), 0);
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(await page.locator(".continue__detail").count(), 0);
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Set up your study",
  );
  assert.equal(
    normalize(await page.locator(".continue__action").innerText()),
    "Set up study",
  );
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "Set exam",
  );
  assert.equal(
    await page.locator(".exam-chip").getAttribute("href"),
    "#/setup",
  );
  assert.equal(
    await page.getByText("Quadratic equations", { exact: true }).count(),
    0,
    "an empty learner must not be shown a fixture topic",
  );
  assert.equal(
    await page.getByRole("heading", { name: "Study a subject" }).isVisible(),
    true,
  );
  assert.equal(await page.locator(".subject-row").count(), 3);
  assert.equal(
    await page.getByRole("link", { name: "Use of English" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByRole("heading", { name: "Your progress" }).count(),
    0,
  );
  assert.equal(await page.getByText("How progress works").count(), 0);
  assert.equal(
    await page.getByText("Answer attempts", { exact: true }).count(),
    0,
  );
  assert.equal(await page.getByText("JAMB UTME").count(), 0);
  assert.equal(await page.getByText("Sample content").count(), 0);
  assert.equal(
    await page.getByRole("link", { name: "About this prototype" }).isVisible(),
    true,
  );
  assert.equal(await page.locator(".today-welcome").isVisible(), true);
  assert.match(
    normalize(await page.locator(".today-welcome").innerText()),
    /^Good (morning|afternoon|evening)\.$/,
  );
  const todayTitleSize = await page
    .locator(".today-title")
    .evaluate((element) => Number.parseFloat(getComputedStyle(element).fontSize));
  const topicSize = await page
    .locator(".continue__title")
    .evaluate((element) => Number.parseFloat(getComputedStyle(element).fontSize));
  const welcomeSize = await page
    .locator(".today-welcome")
    .evaluate((element) => Number.parseFloat(getComputedStyle(element).fontSize));
  assert.ok(
    todayTitleSize > topicSize,
    `Today heading should be larger than the topic title (${todayTitleSize}px vs ${topicSize}px)`,
  );
  assert.ok(
    topicSize > welcomeSize,
    `topic title should be larger than the welcome line (${topicSize}px vs ${welcomeSize}px)`,
  );
  const welcomeDay = await page.evaluate(() =>
    localStorage.getItem("quira.welcome.v1"),
  );
  const localDay = await page.evaluate(() => {
    const now = new Date();
    return [
      now.getFullYear(),
      String(now.getMonth() + 1).padStart(2, "0"),
      String(now.getDate()).padStart(2, "0"),
    ].join("-");
  });
  assert.equal(welcomeDay, localDay, "welcome should record today's local date");

  log("skip link reaches main without changing the route");
  const hashBeforeSkip = new URL(page.url()).hash;
  await page.keyboard.press("Tab");
  const skip = page.locator(".skip-link");
  assert.equal(
    await skip.evaluate((element) => element === document.activeElement),
    true,
    "skip link should be the first tab stop",
  );
  const skipBox = await skip.boundingBox();
  assert.ok(skipBox && skipBox.y >= 0, "focused skip link should be visible");
  await page.keyboard.press("Enter");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "main",
    "skip link should move focus to main",
  );
  assert.equal(
    new URL(page.url()).hash,
    hashBeforeSkip,
    "skip link must not change route",
  );

  await assertNoOverflow("dashboard, 390px");
  await shot("01-dashboard-mobile");
  await shot("01b-dashboard-mobile-full", true);

  await resize(1366, 900);
  assert.equal(await page.locator(".top-nav").isVisible(), true);
  assert.equal(await page.locator(".tabbar").isVisible(), false);
  await assertNoOverflow("dashboard, 1366px");
  await shot("02-dashboard-desktop");
  await resize(390, 844);

  log("checking the welcome message does not repeat on the same day");
  await page.reload({ waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  assert.equal(normalize(await page.locator("h1").innerText()), "Today");
  assert.equal(await page.locator(".today-welcome").count(), 0);

  log("opening study setup from an empty dashboard");
  await page.getByRole("link", { name: "Set up study" }).click();
  await page.waitForURL(/#\/setup$/);
  assert.equal(normalize(await page.locator("h1").innerText()), "Study setup");
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "Set exam",
  );
  assert.equal(await page.getByRole("checkbox").count(), 5);
  assert.equal(
    await page.getByRole("checkbox", { name: "JAMB UTME" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByRole("checkbox", { name: "WAEC" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByRole("checkbox", { name: "Mathematics" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByText("Quadratic equations", { exact: true }).count(),
    0,
  );

  log("selecting two exam goals and all three subjects");
  await page.getByRole("checkbox", { name: "JAMB UTME" }).check();
  await page.getByRole("checkbox", { name: "WAEC" }).check();
  await page.getByRole("checkbox", { name: "Mathematics" }).check();
  await page.getByRole("checkbox", { name: "Use of English" }).check();
  await page.getByRole("checkbox", { name: "Physics" }).check();

  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "JAMB UTME",
  );
  assert.equal(await page.locator("#active-exam").inputValue(), "jamb-utme");
  const setupStored = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("quira.progress.v1") ?? "null"),
  );
  assert.deepEqual(setupStored.selectedExamIds, ["jamb-utme", "waec"]);
  assert.equal(setupStored.activeExamId, "jamb-utme");
  assert.deepEqual(setupStored.selectedSubjectIds, [
    "mathematics",
    "english",
    "physics",
  ]);
  await assertNoOverflow("study setup, 390px");
  await shot("02a-setup-mobile");

  await resize(360, 800);
  await assertNoOverflow("study setup, 360px");
  await resize(1366, 900);
  assert.equal(await page.locator("#active-exam").isVisible(), true);
  await assertNoOverflow("study setup, 1366px");
  await shot("02b-setup-desktop");
  await resize(390, 844);

  await page.getByRole("link", { name: "Done" }).click();
  await page.waitForURL(/#\/$/);
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "JAMB UTME",
  );
  assert.equal(
    await page.locator(".continue").count(),
    0,
    "no activity and no recommendation evidence should not produce a card",
  );
  assert.equal(await page.locator(".continue__title").count(), 0);
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(
    await page.getByText("Quadratic equations", { exact: true }).count(),
    0,
    "an untouched topic must not be recommended",
  );
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(await page.locator(".page--today--direct").count(), 1);
  assert.equal(
    await page.getByRole("heading", { name: "Study a subject" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByText("JAMB UTME").count(),
    1,
    "the active goal should appear once in the header, not be duplicated",
  );
  await assertNoOverflow("dashboard with no activity, 390px");
  await shot("02c-dashboard-no-activity-mobile");

  log("switching the active goal from the header and reloading");
  const examTrigger = page.locator(".exam-chip--button");
  await examTrigger.click();
  assert.equal(await examTrigger.getAttribute("aria-expanded"), "true");
  assert.equal(
    normalize(
      await page.locator('.exam-menu__item[aria-pressed="true"]').innerText(),
    ),
    "JAMB UTME",
  );
  assert.equal(await page.locator(".exam-menu__item").count(), 2);
  await assertNoOverflow("exam goal menu, 390px");
  await shot("02d-exam-goals-mobile", false, false);
  await page.keyboard.press("Escape");
  assert.equal(await examTrigger.getAttribute("aria-expanded"), "false");
  assert.equal(await page.locator(".exam-menu").count(), 0);

  await examTrigger.click();
  await page.locator(".exam-menu__item", { hasText: "WAEC" }).click();
  assert.equal(normalize(await examTrigger.textContent()), "WAEC");
  assert.equal(
    await page.locator(".continue").count(),
    0,
    "switching goals must not invent a continuation",
  );
  const switched = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("quira.progress.v1") ?? "null"),
  );
  assert.equal(switched.activeExamId, "waec");
  assert.deepEqual(switched.selectedExamIds, ["jamb-utme", "waec"]);

  await page.reload({ waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "WAEC",
  );
  assert.equal(await page.locator(".continue").count(), 0);
  assert.equal(
    await page.getByText("Quadratic equations", { exact: true }).count(),
    0,
  );

  await page.locator(".exam-chip--button").click();
  await page.locator(".exam-menu__item", { hasText: "JAMB UTME" }).click();
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "JAMB UTME",
  );

  log("discovering Mathematics through the dashboard subject list");
  await page.locator(".subject-row", { hasText: "Mathematics" }).click();
  await page.waitForURL(/#\/subject\/mathematics$/);
  assert.equal(normalize(await page.locator("h1").innerText()), "Mathematics");
  assert.equal(await page.locator(".topic-card").count(), 1);
  await assertNoOverflow("subject, 390px");
  await shot("02e-subject-mobile");

  await resize(1366, 900);
  await assertNoOverflow("subject, 1366px");
  await shot("02f-subject-desktop");
  await resize(390, 844);

  log("opening the topic from the subject page");
  await page.getByRole("link", { name: "Open lesson" }).click();
  await page.waitForURL(/#\/lesson\/math\.quadratic-equations$/);
  assert.equal(normalize(await page.locator("h1").innerText()), "Quadratic equations");
  await assertNoOverflow("lesson, 390px");
  await shot("03-lesson-mobile");

  await resize(1366, 900);
  await assertNoOverflow("lesson, 1366px");
  await shot("04-lesson-desktop");
  await resize(390, 844);

  log("finishing the lesson and starting practice");
  await page.getByRole("button", { name: "Finish lesson" }).click();
  assert.equal(
    await page.getByRole("heading", { name: "Lesson complete." }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByText("Marked complete on this device").count(),
    0,
  );
  assert.match(
    await page.evaluate(() => document.activeElement?.textContent ?? ""),
    /Practise 3 questions/,
    "focus should move to the practice action after completion",
  );

  log("checking the justified lesson-practice recommendation");
  await page.locator(".tabbar").getByRole("link", { name: "Today" }).click();
  await page.waitForURL(/#\/$/);
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Quadratic equations",
  );
  assert.equal(await page.locator(".continue__detail").count(), 0);
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("button", { name: /Practise 3 questions/ }).isVisible(),
    true,
    "a completed lesson without practice is a defensible recommendation",
  );
  await assertNoOverflow("dashboard recommendation, 390px");
  await shot("04b-dashboard-recommendation-mobile");

  await page.getByRole("button", { name: /Practise 3 questions/ }).click();
  await page.waitForURL(/#\/practice\/math\.quadratic-equations$/);

  const submit = page.getByRole("button", { name: "Submit answer" });
  assert.equal(await submit.isDisabled(), true, "submit starts disabled");
  assert.equal(await page.locator(".feedback").count(), 0);
  await assertNoOverflow("practice unanswered, 390px");
  await shot("05-practice-mobile-unanswered");

  log("submitting a wrong answer, reading feedback, then retrying");
  await option("x = −3 or x = −4");
  assert.equal(await submit.isEnabled(), true);
  await submit.click();
  assert.equal(await feedbackTitle(), "Not quite.");
  assert.equal(
    normalize(await page.locator(".feedback .label").innerText()).toLowerCase(),
    "feedback",
  );
  assert.equal(await page.getByText("deterministic", { exact: false }).count(), 0);
  assert.match(
    normalize(await page.locator(".feedback__explanation").innerText()),
    /two numbers that multiply to 12/i,
  );
  assert.match(
    normalize(await page.locator(".feedback__aside").innerText()),
    /signs inside the brackets/i,
  );
  assert.match(
    await page.evaluate(() => document.activeElement?.className ?? ""),
    /feedback--incorrect/,
    "feedback should receive focus after submission",
  );
  assert.equal(await page.getByRole("button", { name: "Try again" }).isVisible(), true);
  await assertNoOverflow("practice feedback, 390px");
  await shot("06-practice-feedback-mobile", false, false);

  await resize(1366, 900);
  await assertNoOverflow("practice feedback, 1366px");
  await shot("07-practice-feedback-desktop", false, false);
  await resize(390, 844);

  await page.getByRole("button", { name: "Try again" }).click();
  assert.equal(await page.locator(".feedback").count(), 0);
  assert.equal(await submit.isDisabled(), true, "retry clears the selection");
  assert.equal(
    await page.evaluate(() => document.activeElement?.getAttribute("type")),
    "radio",
    "retry returns focus to the first option",
  );
  await option("x = 3 or x = 4");
  await submit.click();
  assert.equal(await feedbackTitle(), "Correct on retry.");

  await page.getByRole("button", { name: "Next question" }).click();
  assert.match(
    normalize(await page.locator(".practice-question").innerText()),
    /equal roots/,
  );
  assert.equal(
    await page.evaluate(
      () => document.activeElement?.classList.contains("practice-question") ?? false,
    ),
    true,
    "the new question heading should receive focus",
  );
  assert.equal(await page.evaluate(() => window.scrollY), 0);
  assert.equal(await page.locator(".feedback").count(), 0);
  assert.equal(await submit.isDisabled(), true);

  log("saving and exiting mid-session, then resuming after a reload");
  await option("6 or −6");
  await page.getByRole("link", { name: "Save & exit" }).click();
  await page.waitForURL(/#\/$/);
  assert.equal(
    await page.getByRole("link", { name: "Continue studying" }).isVisible(),
    true,
  );
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Quadratic equations",
  );
  assert.equal(
    normalize(await page.locator(".continue__detail").innerText()),
    "Question 2 of 3",
  );
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(await page.locator(".continue__top").count(), 0);
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("heading", { name: "Your progress" }).count(),
    0,
  );
  const stored = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("quira.progress.v1") ?? "null"),
  );
  assert.equal(stored.session.index, 1);
  assert.equal(stored.session.answers.length, 1);
  assert.equal(stored.session.answers[0].firstTryCorrect, false);
  await assertNoOverflow("dashboard resumable, 390px");
  await shot("08-dashboard-resume-mobile");

  await page.reload({ waitUntil: "networkidle" });
  await page.getByRole("link", { name: "Continue studying" }).waitFor();
  assert.equal(
    normalize(await page.locator(".continue__detail").innerText()),
    "Question 2 of 3",
  );
  assert.equal(await page.locator(".continue__meta").count(), 0);

  await page.getByRole("link", { name: "Continue studying" }).click();
  await page.waitForURL(/#\/practice\/math\.quadratic-equations$/);
  assert.match(
    normalize(await page.locator(".practice-question").innerText()),
    /equal roots/,
  );
  assert.equal(await page.locator(".feedback").count(), 0);
  assert.equal(await submit.isDisabled(), true, "unsubmitted choice is not restored");

  await option("6 or −6");
  await submit.click();
  assert.equal(await feedbackTitle(), "Correct.");
  await page.getByRole("button", { name: "Next question" }).click();
  assert.match(
    normalize(await page.locator(".practice-question").innerText()),
    /product of the roots/,
  );

  log("finishing the session: wrong, retry, then summary");
  await option("2/3");
  await submit.click();
  assert.equal(await feedbackTitle(), "Not quite.");
  await page.getByRole("button", { name: "Try again" }).click();
  await option("3/2");
  await submit.click();
  assert.equal(await feedbackTitle(), "Correct on retry.");
  await page.getByRole("button", { name: "See summary" }).click();
  await page.waitForURL(/#\/summary$/);
  assert.equal(
    normalize(await page.locator("h1").innerText()),
    "Quadratic equations",
  );
  assert.equal(
    normalize(
      await page.locator(".page-head--summary .eyebrow").innerText(),
    ).toLowerCase(),
    "session complete · mathematics",
  );
  assert.equal(await page.locator(".summary-stats > div").count(), 3);

  assert.equal(await summaryValue("First-try score"), "1/3");
  assert.equal(await summaryValue("Total attempts"), "5");
  assert.equal(await summaryValue("Solved by the end"), "3/3");
  assert.equal(await page.getByText("First-try accuracy").count(), 0);

  const chips = (
    await page.locator(".review-item .chip").allInnerTexts()
  ).map((text) => normalize(text).toLowerCase());
  assert.deepEqual(chips, [
    "correct after retry",
    "correct first try",
    "correct after retry",
  ]);
  const bars = await page
    .locator(".summary-bar span")
    .evaluateAll((nodes) => nodes.map((node) => node.dataset.state));
  assert.deepEqual(bars, ["retried", "correct", "retried"]);
  const firstReview = page.locator(".review-item").first();
  assert.match(
    normalize(await firstReview.innerText()),
    /First try:? B\. x = −3 or x = −4/,
  );
  assert.match(
    normalize(await firstReview.innerText()),
    /Final answer:? A\. x = 3 or x = 4/,
  );
  assert.equal(
    await page.locator('.tabbar [aria-current="page"]').innerText(),
    "Learn",
  );
  await page.getByText("Read the explanation").first().click();
  assert.equal(await page.locator(".review-details p").first().isVisible(), true);

  await assertNoOverflow("summary, 390px");
  await shot("09-summary-mobile");
  await shot("09b-summary-mobile-full", true);

  await resize(1366, 900);
  await assertNoOverflow("summary, 1366px");
  await shot("10-summary-desktop");
  await resize(390, 844);

  log("returning to Today and checking the completed-session state");
  await page.getByRole("link", { name: "Back to Today" }).click();
  await page.waitForURL(/#\/$/);
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Quadratic equations",
  );
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(await page.locator(".continue__detail").count(), 0);
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("link", { name: "Review last session" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByRole("heading", { name: "Your progress" }).isVisible(),
    true,
  );
  assert.equal(
    normalize(await page.locator(".progress-teaser__topic").innerText()),
    "Quadratic equations",
  );
  assert.equal(
    await page.getByRole("link", { name: "See your progress" }).isVisible(),
    true,
  );
  assert.equal(await page.getByRole("link", { name: "See the topic" }).count(), 0);
  assert.equal(await page.locator(".page--today .btn--primary").count(), 1);
  await shot("11-dashboard-complete-mobile");

  log("switching goals after activity and checking history survives");
  await page.locator(".exam-chip--button").click();
  await page.locator(".exam-menu__item", { hasText: "WAEC" }).click();
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "WAEC",
  );
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Quadratic equations",
  );
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(await page.locator(".continue__detail").count(), 0);
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("link", { name: "Review last session" }).isVisible(),
    true,
  );
  assert.equal(
    await page.getByRole("heading", { name: "Your progress" }).isVisible(),
    true,
  );
  await page.reload({ waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "WAEC",
  );
  assert.equal(
    await page.getByRole("link", { name: "Review last session" }).isVisible(),
    true,
  );
  const afterSwitch = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("quira.progress.v1") ?? "null"),
  );
  assert.equal(afterSwitch.activeExamId, "waec");
  assert.equal(afterSwitch.attempts.length, 5);
  assert.deepEqual(afterSwitch.completedLessons, [
    "math.quadratic-equations",
  ]);
  assert.ok(afterSwitch.session?.completedAt);

  log("checking the Progress view and recorded numbers");
  await page.locator(".tabbar").getByRole("link", { name: "Progress" }).click();
  await page.waitForURL(/#\/progress$/);
  assert.equal(await progressValue("Answer attempts"), "5");
  assert.equal(await progressValue("First-try accuracy"), "33%");
  assert.equal(await progressValue("Lessons completed"), "1");
  assert.equal(await progressValue("Study days"), "1");
  assert.equal(await page.getByText("What the numbers mean").count(), 0);
  const topicRow = page.locator(".topic-table__row", { hasText: "Quadratic equations" });
  const topicCells = topicRow.locator('[role="cell"]');
  assert.equal(normalize(await topicCells.nth(1).innerText()), "5");
  assert.equal(normalize(await topicCells.nth(3).innerText()), "33%");
  assert.match(normalize(await topicRow.innerText()), /Lesson read/);
  await assertNoOverflow("progress, 390px");
  await shot("12-progress-mobile");
  await shot("12b-progress-mobile-full", true);

  await resize(1366, 900);
  await assertNoOverflow("progress, 1366px");
  await shot("13-progress-desktop");
  await shot("13b-progress-desktop-full", true);
  await resize(390, 844);

  log("checking a 360px screen for overflow");
  await resize(360, 800);
  await page.locator(".tabbar").getByRole("link", { name: "Today" }).click();
  await page.waitForURL(/#\/$/);
  await assertNoOverflow("dashboard, 360px");
  await shot("14b-dashboard-360");
  await page.goto(`${BASE}/#/summary`, { waitUntil: "networkidle" });
  await page.locator("h1").waitFor();
  await assertNoOverflow("summary, 360px");
  await shot("14-summary-360");
  await resize(390, 844);

  log("resetting local progress and study setup");
  await page.locator(".tabbar").getByRole("link", { name: "Progress" }).click();
  await page.waitForURL(/#\/progress$/);
  page.once("dialog", (dialog) => dialog.accept());
  await page.getByRole("button", { name: "Reset study data" }).click();
  await page.waitForURL(/#\/$/);
  await page.getByRole("link", { name: "Set up study" }).waitFor();
  const reset = await page.evaluate(() =>
    JSON.parse(localStorage.getItem("quira.progress.v1") ?? "null"),
  );
  assert.deepEqual(reset.attempts, []);
  assert.deepEqual(reset.completedLessons, []);
  assert.equal(reset.session, null);
  assert.equal(reset.lastTopicId, null);
  assert.deepEqual(reset.selectedExamIds, []);
  assert.equal(reset.activeExamId, null);
  assert.deepEqual(reset.selectedSubjectIds, []);
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "Set exam",
  );
  assert.equal(
    normalize(await page.locator(".continue__title").innerText()),
    "Set up your study",
  );
  assert.equal(
    await page.getByRole("link", { name: "Start the lesson" }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("link", { name: "Continue studying" }).count(),
    0,
  );
  assert.equal(
    await page.getByRole("heading", { name: "Your progress" }).count(),
    0,
  );

  await page.reload({ waitUntil: "networkidle" });
  await page.getByRole("link", { name: "Set up study" }).waitFor();
  await assertNoOverflow("dashboard after reset, 390px");

  log("checking the Learn index after reset");
  await page.locator(".tabbar").getByRole("link", { name: "Learn" }).click();
  await page.waitForURL(/#\/learn$/);
  assert.equal(await page.locator(".subject-row").count(), 3);
  assert.equal(await page.getByText("About this slice").count(), 0);
  assert.equal(await page.locator(".subject-row__desc").count(), 0);
  assert.equal(
    await page
      .getByText("Build the algebra that underpins so many exam questions", {
        exact: false,
      })
      .count(),
    0,
  );
  await assertNoOverflow("learn, 390px");
  await shot("15-learn-mobile");

  log("checking About for prototype context");
  await page.getByRole("link", { name: "About this prototype" }).click();
  await page.waitForURL(/#\/about$/);
  assert.equal(
    normalize(await page.locator("h1").innerText()),
    "About this prototype",
  );
  const aboutCopy = normalize(await page.locator(".about-copy").innerText());
  assert.match(aboutCopy, /not past questions/i);
  assert.match(aboutCopy, /Flutter client with a Rust backend/i);
  assert.match(aboutCopy, /clearing site data removes it/i);
  await assertNoOverflow("about, 390px");
  await shot("16-about-mobile");

  await resize(1366, 900);
  await assertNoOverflow("about, 1366px");
  await shot("17-about-desktop");
  await resize(390, 844);

  log("checking a fully covered topic with no qualifying recommendation");
  const perfectState = {
    version: 1,
    attempts: ["math.quad.1", "math.quad.2", "math.quad.3"].map(
      (questionId, index) => ({
        id: `perfect-attempt-${index + 1}`,
        topicId: "math.quadratic-equations",
        questionId,
        optionId: "a",
        correct: true,
        attemptNumber: 1,
        at: "2026-10-29T08:00:00.000Z",
      }),
    ),
    completedLessons: ["math.quadratic-equations"],
    session: {
      id: "perfect-session",
      topicId: "math.quadratic-equations",
      startedAt: "2026-10-29T08:00:00.000Z",
      index: 3,
      answers: ["math.quad.1", "math.quad.2", "math.quad.3"].map(
        (questionId) => ({
          questionId,
          attempts: 1,
          firstTryCorrect: true,
          solved: true,
          lastSelectedOptionId: "a",
          firstSelectedOptionId: "a",
        }),
      ),
      completedAt: "2026-10-29T08:10:00.000Z",
    },
    lastTopicId: "math.quadratic-equations",
    selectedExamIds: ["jamb-utme", "waec"],
    activeExamId: "waec",
    selectedSubjectIds: ["mathematics", "english", "physics"],
  };
  await page.evaluate(
    (state) => localStorage.setItem("quira.progress.v1", JSON.stringify(state)),
    perfectState,
  );
  await page.evaluate(() => {
    window.location.hash = "#/";
  });
  await page.reload({ waitUntil: "networkidle" });
  await page.locator("h1").first().waitFor();
  await settle();
  assert.equal(
    normalize(await page.locator(".exam-chip").textContent()),
    "WAEC",
  );
  assert.equal(
    await page.locator(".continue").count(),
    0,
    "a fully covered topic must not produce a recommendation",
  );
  assert.equal(await page.locator(".continue__title").count(), 0);
  assert.equal(await page.locator(".continue__meta").count(), 0);
  assert.equal(
    await page.getByText("Mathematics · Review", { exact: true }).count(),
    0,
  );
  assert.equal(await page.locator(".page--today--direct").count(), 1);
  assert.equal(
    await page.getByRole("heading", { name: "Study a subject" }).isVisible(),
    true,
  );
  assert.equal(
    normalize(await page.locator(".progress-teaser__topic").innerText()),
    "Quadratic equations",
    "completed work may appear in progress without becoming a new suggestion",
  );
  await assertNoOverflow("dashboard with no recommendation, 390px");
  await shot("18-dashboard-no-recommendation-mobile");

  assert.deepEqual(consoleErrors, [], "console and network errors");
  log("all journey, persistence, layout and reset checks passed");
} catch (error) {
  failures.push(error);
  console.error("\nVERIFICATION FAILED");
  console.error(error);
  await page.screenshot({
    path: `${OUT}/failure.png`,
    fullPage: true,
    animations: "disabled",
  });
} finally {
  await browser.close();
}

if (failures.length > 0) process.exit(1);
