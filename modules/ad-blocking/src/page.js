// Runs in every page, separated from the page's own scripts. It reports the classes and ids a page uses,
// so that the module adds only the styles that matter there, and applies rules that CSS cannot express.
(() => {
  "use strict";

  /** How long changes of the page are collected before they are handled. */
  const COLLECT_MS = 100;
  /** Names per message. Longer lists are split. */
  const MAX_NAMES = 5000;

  const knownClasses = new Set();
  const knownIds = new Set();
  let newClasses = [];
  let newIds = [];
  let rules = [];
  let mayReport = true;
  let isFirstReport = true;
  let isWaiting = false;

  /** A test for a text argument, which is `/expression/flags` or literal text. */
  function textTest(argument, compare) {
    const expression = /^\/(.+)\/([imu]*)$/s.exec(argument);
    if (!expression) return (text) => compare(text, argument);
    const [, source, flags] = expression;
    const pattern = new RegExp(source, flags);
    return (text) => pattern.test(text);
  }

  const contains = (text, part) => text.includes(part);
  const equals = (text, other) => text === other;
  const unquote = (text) => text.trim().replace(/^(["'])(.*)\1$/s, "$2");

  function cssTest(argument, pseudo) {
    const colon = argument.indexOf(":");
    const property = argument.slice(0, colon).trim();
    const matches = textTest(argument.slice(colon + 1).trim(), equals);
    return (element) =>
      matches(getComputedStyle(element, pseudo).getPropertyValue(property));
  }

  function attributeTest(argument) {
    const parts = /^("(?:[^"\\]|\\.)*"|[^=]+)(?:=(.*))?$/s.exec(
      argument.trim(),
    );
    if (!parts) return () => false;
    const nameMatches = textTest(unquote(parts[1]), equals);
    const valueMatches =
      parts[2] === undefined ? () => true : textTest(unquote(parts[2]), equals);
    return (element) =>
      Array.from(element.attributes).some(
        (attribute) =>
          nameMatches(attribute.name) && valueMatches(attribute.value),
      );
  }

  /** Continues from an element with a selector such as ` > .ad`, or tests the element itself. */
  function selectFrom(element, selector) {
    if (!/^\s*[>+~]|^\s/.test(selector))
      return element.matches(selector) ? [element] : [];
    const parent = element.parentElement;
    if (!parent) return [];
    const position = Array.prototype.indexOf.call(parent.children, element) + 1;
    return parent.querySelectorAll(
      `:scope > :nth-child(${position})${selector}`,
    );
  }

  function ancestor(element, argument) {
    const steps = Number(argument);
    if (!Number.isInteger(steps))
      return element.parentElement?.closest(argument);
    let current = element;
    for (let step = 0; step < steps && current; step += 1)
      current = current.parentElement;
    return current;
  }

  function evaluatePath(node, path) {
    const type = XPathResult.UNORDERED_NODE_SNAPSHOT_TYPE;
    const result = document.evaluate(path, node, null, type, null);
    return Array.from({ length: result.snapshotLength }, (_, index) =>
      result.snapshotItem(index),
    ).filter((found) => found instanceof Element);
  }

  const keepIf = (test) => (nodes) => nodes.filter(test);

  /** One step of a rule: from the elements so far to the next ones. */
  const STEPS = {
    "css-selector": (selector) => (nodes, isStart) =>
      isStart
        ? Array.from(document.querySelectorAll(selector))
        : nodes.flatMap((node) => Array.from(selectFrom(node, selector))),
    "has-text": (argument) => {
      const matches = textTest(argument, contains);
      return keepIf((node) => matches(node.textContent));
    },
    "matches-attr": (argument) => keepIf(attributeTest(argument)),
    "matches-css": (argument) => keepIf(cssTest(argument)),
    "matches-css-before": (argument) => keepIf(cssTest(argument, "::before")),
    "matches-css-after": (argument) => keepIf(cssTest(argument, "::after")),
    "matches-path": (argument) => {
      const matches = textTest(argument, contains);
      return (nodes) =>
        matches(location.pathname + location.search) ? nodes : [];
    },
    "min-text-length": (argument) =>
      keepIf((node) => node.textContent.length >= Number(argument)),
    upward: (argument) => (nodes) =>
      nodes.map((node) => ancestor(node, argument)).filter(Boolean),
    xpath: (argument) => (nodes, isStart) =>
      isStart
        ? evaluatePath(document, argument)
        : nodes.flatMap((node) => evaluatePath(node, argument)),
  };

  /** What happens to the elements a rule finds. */
  const ACTIONS = {
    hide: () => (element) => {
      element.style.setProperty("display", "none", "important");
    },
    remove: () => (element) => {
      element.remove();
    },
    style: (declarations) => (element) => {
      const present = element.getAttribute("style") ?? "";
      if (!present.endsWith(declarations)) {
        element.setAttribute(
          "style",
          present ? `${present};${declarations}` : declarations,
        );
      }
    },
    "remove-attr": (argument) => {
      const matches = textTest(unquote(argument), equals);
      return (element) => {
        for (const name of element.getAttributeNames()) {
          if (matches(name)) element.removeAttribute(name);
        }
      };
    },
    "remove-class": (argument) => {
      const matches = textTest(unquote(argument), equals);
      return (element) => {
        for (const name of Array.from(element.classList)) {
          if (matches(name)) element.classList.remove(name);
        }
      };
    },
  };

  /** Prepares a rule, or returns `null` if this version does not know a part of it. */
  function prepare(json) {
    try {
      const { selector, action } = JSON.parse(json);
      const steps = selector.map(({ type, arg }) => STEPS[type](arg));
      return { steps, act: ACTIONS[action?.type ?? "hide"](action?.arg) };
    } catch {
      return null;
    }
  }

  function applyRules() {
    for (const { steps, act } of rules) {
      try {
        const found = steps.reduce(
          (nodes, step, index) => step(nodes, index === 0),
          [],
        );
        found.forEach(act);
      } catch {
        // A selector the browser does not know must not stop the other rules.
      }
    }
  }

  function noteElement(element) {
    const { id } = element;
    if (id && typeof id === "string" && !knownIds.has(id)) {
      knownIds.add(id);
      newIds.push(id);
    }
    for (const name of element.classList) {
      if (!knownClasses.has(name)) {
        knownClasses.add(name);
        newClasses.push(name);
      }
    }
  }

  function noteTree(root) {
    noteElement(root);
    for (const element of root.querySelectorAll("[class], [id]"))
      noteElement(element);
  }

  function report() {
    while (isFirstReport || newClasses.length > 0 || newIds.length > 0) {
      meow.postMessage({
        classes: newClasses.splice(0, MAX_NAMES),
        ids: newIds.splice(0, MAX_NAMES),
        first: isFirstReport,
      });
      isFirstReport = false;
    }
  }

  function handleChanges() {
    isWaiting = false;
    if (mayReport) report();
    applyRules();
  }

  const observer = new MutationObserver((changes) => {
    if (mayReport) {
      for (const { type, target, addedNodes } of changes) {
        if (type === "attributes") noteElement(target);
        for (const node of addedNodes)
          if (node instanceof Element) noteTree(node);
      }
    }
    if (isWaiting) return;
    isWaiting = true;
    setTimeout(handleChanges, COLLECT_MS);
  });

  meow.onMessage((instructions) => {
    rules = instructions.rules.map(prepare).filter(Boolean);
    mayReport = instructions.observe;
    if (!mayReport && rules.length === 0) observer.disconnect();
    applyRules();
  });

  observer.observe(document, {
    attributes: true,
    attributeFilter: ["class", "id"],
    childList: true,
    subtree: true,
  });
  if (document.documentElement) noteTree(document.documentElement);
  report();
})();
