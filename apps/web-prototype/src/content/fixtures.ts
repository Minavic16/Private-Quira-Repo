import type { Question, Subject, Topic } from "./types.ts";

const quadraticQuestions: Question[] = [
  {
    id: "math.quad.1",
    topicId: "math.quadratic-equations",
    prompt: "Solve x² − 7x + 12 = 0.",
    options: [
      { id: "a", text: "x = 3 or x = 4" },
      { id: "b", text: "x = −3 or x = −4" },
      { id: "c", text: "x = 2 or x = 6" },
      { id: "d", text: "x = −2 or x = −6" },
    ],
    correctOptionId: "a",
    explanation:
      "Look for two numbers that multiply to 12 and add to −7: −3 and −4. So x² − 7x + 12 = (x − 3)(x − 4), giving x = 3 or x = 4. Substituting either value back into the original equation gives zero, which confirms the result.",
    misconception:
      "The signs inside the brackets are easy to flip. If the middle term is −7x, both factors need to subtract.",
  },
  {
    id: "math.quad.2",
    topicId: "math.quadratic-equations",
    prompt: "If x² + kx + 9 = 0 has equal roots, what is k?",
    options: [
      { id: "a", text: "6 only" },
      { id: "b", text: "−6 only" },
      { id: "c", text: "6 or −6" },
      { id: "d", text: "9" },
    ],
    correctOptionId: "c",
    explanation:
      "A quadratic has equal roots when its discriminant is zero: b² − 4ac = 0. Here a = 1, b = k and c = 9, so k² − 36 = 0. That gives k = 6 or k = −6. Both values produce a perfect square, so both are valid.",
    misconception:
      "Taking the square root of 36 gives two values, not one. The question asks for every possible k.",
  },
  {
    id: "math.quad.3",
    topicId: "math.quadratic-equations",
    prompt: "What is the product of the roots of 2x² − 5x + 3 = 0?",
    options: [
      { id: "a", text: "3/2" },
      { id: "b", text: "5/2" },
      { id: "c", text: "−3/2" },
      { id: "d", text: "2/3" },
    ],
    correctOptionId: "a",
    explanation:
      "For ax² + bx + c = 0, the product of the roots is c/a. Here a = 2 and c = 3, so the product is 3/2. The sum would be −b/a = 5/2, which is a different quantity.",
    misconception:
      "The sum and product formulas are often swapped. Product is c/a; sum is −b/a.",
  },
];

const concordQuestions: Question[] = [
  {
    id: "english.concord.1",
    topicId: "english.concord",
    prompt: "Choose the option that best completes the sentence: “The list of items ___ on the desk.”",
    options: [
      { id: "a", text: "is" },
      { id: "b", text: "are" },
      { id: "c", text: "were" },
      { id: "d", text: "have been" },
    ],
    correctOptionId: "a",
    explanation:
      "The subject is “the list”, which is singular. “Of items” is a prepositional phrase describing the list; it does not change the subject. A singular subject takes a singular verb: the list is on the desk.",
    misconception:
      "The plural noun nearest the verb — “items” — is not the subject. Find the head noun first.",
  },
  {
    id: "english.concord.2",
    topicId: "english.concord",
    prompt: "Choose the option that best completes the sentence: “Neither the teacher nor the students ___ ready when the bell rang.”",
    options: [
      { id: "a", text: "was" },
      { id: "b", text: "were" },
      { id: "c", text: "is" },
      { id: "d", text: "be" },
    ],
    correctOptionId: "b",
    explanation:
      "With “neither … nor”, the verb usually agrees with the subject nearest to it. The nearest subject is “the students”, which is plural, so “were” is correct. The sentence is also in the past tense.",
    misconception:
      "Some rules ask you to look at the first subject. For neither/nor, the nearer subject controls the verb.",
  },
  {
    id: "english.concord.3",
    topicId: "english.concord",
    prompt: "Choose the option that best completes the sentence: “One of the boys ___ absent yesterday.”",
    options: [
      { id: "a", text: "was" },
      { id: "b", text: "were" },
      { id: "c", text: "are" },
      { id: "d", text: "have" },
    ],
    correctOptionId: "a",
    explanation:
      "The subject is “one”, not “boys”. “Of the boys” tells us which group the one belongs to. “One” is singular, and “yesterday” signals past tense, so “was” is correct.",
    misconception:
      "The plural noun after “of” pulls the ear toward “were”. The head word “one” decides the verb.",
  },
];

const newtonQuestions: Question[] = [
  {
    id: "physics.newton.1",
    topicId: "physics.newtons-laws",
    prompt: "A 4 kg object accelerates at 3 m/s². What is the net force acting on it?",
    options: [
      { id: "a", text: "1.33 N" },
      { id: "b", text: "7 N" },
      { id: "c", text: "12 N" },
      { id: "d", text: "24 N" },
    ],
    correctOptionId: "c",
    explanation:
      "Newton’s second law gives F = ma. With m = 4 kg and a = 3 m/s², the net force is 4 × 3 = 12 N. The unit newton is defined as kg·m/s².",
    misconception:
      "Adding mass and acceleration is not a physical relationship. Multiply them.",
  },
  {
    id: "physics.newton.2",
    topicId: "physics.newtons-laws",
    prompt: "A passenger lurches forward when a bus stops suddenly. Which law best explains this?",
    options: [
      { id: "a", text: "Newton’s first law" },
      { id: "b", text: "Newton’s second law" },
      { id: "c", text: "Newton’s third law" },
      { id: "d", text: "The law of conservation of energy" },
    ],
    correctOptionId: "a",
    explanation:
      "The passenger is already moving with the bus. When the bus stops, no forward force acts on the passenger, so their body tends to keep moving. That tendency is inertia, described by Newton’s first law.",
    misconception:
      "It can feel as though a force throws you forward. In the bus frame, there is no forward force — only the absence of one.",
  },
  {
    id: "physics.newton.3",
    topicId: "physics.newtons-laws",
    prompt: "In Newton’s third law, an action–reaction pair acts on…",
    options: [
      { id: "a", text: "the same body" },
      { id: "b", text: "two different bodies" },
      { id: "c", text: "only moving bodies" },
      { id: "d", text: "only bodies in contact" },
    ],
    correctOptionId: "b",
    explanation:
      "Action and reaction are equal in size, opposite in direction, and act on two different bodies. Because they act on different bodies, they do not cancel out. For example, Earth pulls you down and you pull Earth up.",
    misconception:
      "Equal and opposite forces on the same body would cancel. Third-law pairs are always on separate bodies.",
  },
];

const quadraticTopic: Topic = {
  id: "math.quadratic-equations",
  subjectId: "mathematics",
  title: "Quadratic equations",
  summary:
    "Read a quadratic in standard form, factorise it with confidence, and check what the roots actually mean.",
  level: "Foundation",
  minutes: 7,
  objectives: [
    "Recognise the standard form ax² + bx + c = 0.",
    "Solve a factorable quadratic using the zero-product idea.",
    "Check roots by substitution and use sum and product relationships.",
  ],
  sections: [
    {
      id: "connect",
      label: "Connect",
      title: "You already know how to expand brackets",
      paragraphs: [
        "If you multiply (x − 2)(x − 3), you get x² − 5x + 6. Solving a quadratic equation reverses that movement: start with x² − 5x + 6 and ask which two brackets produced it.",
        "That reversal is useful because of one simple fact: if two numbers multiply to zero, at least one of them must be zero. Once the expression is written as a product, each bracket can be set to zero on its own.",
      ],
    },
    {
      id: "concept",
      label: "Concept",
      title: "Standard form, then factors",
      paragraphs: [
        "A quadratic equation can always be rearranged into the standard form ax² + bx + c = 0, where a is not zero. For factorising, we usually want a = 1 first. Move every term to one side before you begin.",
        "For x² + bx + c, look for two numbers that multiply to c and add to b. Those numbers fill the two brackets. The order of the brackets does not matter, but the signs do.",
      ],
      example: {
        title: "Worked example",
        lines: [
          "x² − 5x + 6 = 0",
          "Two numbers multiply to 6 and add to −5:  −2 and −3.",
          "(x − 2)(x − 3) = 0",
          "x − 2 = 0  or  x − 3 = 0",
          "x = 2  or  x = 3",
        ],
        note: "Check: 2² − 5(2) + 6 = 0, and 3² − 5(3) + 6 = 0.",
      },
    },
    {
      id: "check",
      label: "Check",
      title: "Roots are evidence, not decoration",
      paragraphs: [
        "A root is a value that makes the equation true. Substituting it back is the cheapest check available, and it catches sign errors that look convincing on paper.",
        "Two useful shortcuts come from the coefficients: the sum of the roots is −b/a, and the product is c/a. They are especially helpful when the roots are messy or when the question only asks about their relationship.",
      ],
    },
    {
      id: "consolidate",
      label: "Consolidate",
      title: "Before you practise",
      paragraphs: [
        "Ask yourself three questions: Is the equation in standard form? Do my two numbers multiply to c and add to b? Do both roots survive substitution?",
        "In the practice set, one question tests factorising directly, one tests the equal-roots condition, and one asks about the product of roots. Read each question before reaching for a method.",
      ],
    },
  ],
  questions: quadraticQuestions,
};

const concordTopic: Topic = {
  id: "english.concord",
  subjectId: "english",
  title: "Subject–verb agreement",
  summary:
    "Find the real subject of a sentence, ignore the phrases around it, and make the verb agree.",
  level: "Foundation",
  minutes: 6,
  objectives: [
    "Identify the head noun of a subject.",
    "Ignore prepositional phrases between subject and verb.",
    "Apply the nearest-subject rule for either/or and neither/nor.",
  ],
  sections: [
    {
      id: "connect",
      label: "Connect",
      title: "You already match verbs to subjects",
      paragraphs: [
        "You say “the boy runs” but “the boys run” without thinking about it. Concord is that same habit made explicit. The verb changes to match the subject in number, and sometimes in person.",
        "Most errors happen when a phrase sits between the subject and the verb. The ear listens to the nearest noun; the grammar asks for the head noun.",
      ],
    },
    {
      id: "concept",
      label: "Concept",
      title: "Find the head noun first",
      paragraphs: [
        "The head noun is the word the subject is really about. In “the list of items”, the head noun is “list”. “Of items” is a prepositional phrase, and prepositional phrases do not control the verb.",
        "With “either … or” and “neither … nor”, the verb agrees with the subject nearest to it. With “one of the + plural noun”, the subject is “one”, so the verb is singular.",
      ],
      example: {
        title: "Worked example",
        lines: [
          "The quality of the answers  →  head noun: quality",
          "The quality of the answers is  →  singular verb",
          "Neither the principal nor the teachers were  →  nearest: teachers",
          "One of the students has  →  head noun: one",
        ],
        note: "Cross out the prepositional phrase and read the sentence again. The correct verb usually becomes obvious.",
      },
    },
    {
      id: "check",
      label: "Check",
      title: "Test the sentence in both directions",
      paragraphs: [
        "Try the singular and plural verb aloud. If the sentence sounds wrong with both, the problem may be tense rather than concord.",
        "Watch for collective nouns and indefinite pronouns. “The team is” is normal in Nigerian and British English when the team acts as one unit; “everyone has”, not “everyone have”.",
      ],
    },
    {
      id: "consolidate",
      label: "Consolidate",
      title: "Before you practise",
      paragraphs: [
        "For each practice sentence, underline the verb, then trace back to its subject. Cross out any phrase beginning with of, in, with, or along with.",
        "The three questions move from a simple intervening phrase to neither/nor and then to “one of”. Notice which rule each one is testing.",
      ],
    },
  ],
  questions: concordQuestions,
};

const newtonTopic: Topic = {
  id: "physics.newtons-laws",
  subjectId: "physics",
  title: "Newton’s laws of motion",
  summary:
    "Use inertia, F = ma, and action–reaction to explain motion you see every day.",
  level: "Building",
  minutes: 8,
  objectives: [
    "State each of Newton’s three laws in plain language.",
    "Use F = ma to calculate force, mass, or acceleration.",
    "Distinguish an action–reaction pair from balanced forces.",
  ],
  sections: [
    {
      id: "connect",
      label: "Connect",
      title: "Motion feels obvious until you explain it",
      paragraphs: [
        "A ball rolls to a stop on a rough floor. A bus throws you forward when it brakes. A gun kicks back when it fires. Each event looks different, but all three are explained by the same three laws.",
        "The laws are not three separate facts to memorise. They answer three different questions: what happens without a net force, what happens with one, and where forces come from.",
      ],
    },
    {
      id: "concept",
      label: "Concept",
      title: "Three laws, three questions",
      paragraphs: [
        "First law: an object stays at rest or moves at constant velocity unless a net external force acts on it. This is inertia. “Net” matters: balanced forces change nothing.",
        "Second law: the net force equals mass times acceleration, F = ma. Third law: if A exerts a force on B, B exerts an equal and opposite force on A. Those two forces act on different bodies, so they never cancel.",
      ],
      example: {
        title: "Worked example",
        lines: [
          "A 2 kg trolley is pushed with a net force of 6 N.",
          "F = ma  →  6 = 2a",
          "a = 3 m/s²",
          "The acceleration is in the direction of the net force.",
        ],
        note: "If friction also acts, use the net force — not the pushing force alone.",
      },
    },
    {
      id: "check",
      label: "Check",
      title: "Where students lose marks",
      paragraphs: [
        "The most common error is adding forces that act on different bodies. Action and reaction are equal and opposite, but they do not form a balanced pair on one object.",
        "The second most common error is using the applied force when friction is present. Always calculate the resultant force first, then divide by mass.",
      ],
    },
    {
      id: "consolidate",
      label: "Consolidate",
      title: "Before you practise",
      paragraphs: [
        "For each question, name the law or formula before substituting numbers. That single habit makes your reasoning visible and your mistakes easier to find.",
        "Question one is a direct calculation, question two is a familiar situation, and question three tests the wording of the third law.",
      ],
    },
  ],
  questions: newtonQuestions,
};

export const subjects: Subject[] = [
  {
    id: "mathematics",
    name: "Mathematics",
    area: "Algebra",
    description:
      "Build the algebra that underpins so many exam questions, one small idea at a time.",
    topics: [quadraticTopic],
  },
  {
    id: "english",
    name: "Use of English",
    area: "Grammar",
    description:
      "Tighten the grammar decisions that are easy to lose marks on under time pressure.",
    topics: [concordTopic],
  },
  {
    id: "physics",
    name: "Physics",
    area: "Mechanics",
    description:
      "Explain everyday motion with the three laws that underpin mechanics.",
    topics: [newtonTopic],
  },
];

export const allTopics: Topic[] = subjects.flatMap((subject) => subject.topics);

export function findSubject(subjectId: string): Subject | undefined {
  return subjects.find((subject) => subject.id === subjectId);
}

export function findTopic(topicId: string): Topic | undefined {
  return allTopics.find((topic) => topic.id === topicId);
}

export function findSubjectForTopic(topicId: string): Subject | undefined {
  const topic = findTopic(topicId);
  return topic ? findSubject(topic.subjectId) : undefined;
}
