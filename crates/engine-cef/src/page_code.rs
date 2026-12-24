//! The JavaScript around the scripts of modules.

use std::borrow::Cow;

use meow_core::IsolatedScript;
use meow_module_api::{
    UrlPattern,
    pages::{RunAt, StyleId},
};
use serde_json::Value;

/// Asks for the additions to a new document, applies the styles and returns the scripts. Nothing of
/// it stays in the page, and a page without additions loads as usual.
///
/// The request names the type of a page that is not HTML, because a module may want to show it. How comes
/// back in `view`. Chromium turns some types into plain text, but still knows what the website sent.
pub(crate) const LOAD_ADDITIONS: &str = r"
(() => {
  try {
    let kind = '';
    if (window === top && !/^(text\/html|application\/xhtml\+xml)$/.test(document.contentType)) {
      kind = performance.getEntriesByType('navigation')[0]?.contentType || document.contentType;
    }
    if (!kind && location.protocol === 'file:') return [];
    const request = new XMLHttpRequest();
    const address = location.href.split('#', 1)[0];
    request.open('GET', 'meow-page://document/' + kind + '?' + address, false);
    request.send();
    if (!request.responseText) return [];
    const { styles, scripts, view } = JSON.parse(request.responseText);
    for (const style of styles) {
      const sheet = new CSSStyleSheet();
      sheet.replaceSync(style);
      document.adoptedStyleSheets.push(sheet);
    }
    if (view) {
      // A website can forbid scripts. Then nothing that waits for an event ever runs.
      let isBlocked = true;
      const probe = new EventTarget();
      probe.addEventListener('probe', () => {
        isBlocked = false;
      });
      probe.dispatchEvent(new Event('probe'));
      scripts.view = { ...view, kind, isBlocked };
    }
    return scripts;
  } catch {
    return [];
  }
})()";

/// The connection of isolated scripts to their module, in the environment of that module.
const CHANNEL: &str = r"
globalThis.meow ??= (() => {
  const listeners = [];
  return Object.freeze({
    postMessage(value) {
      const body = location.href + '\n' + JSON.stringify(value);
      fetch('meow-page://message/' + MODULE, { method: 'POST', body }).catch(() => {});
    },
    onMessage(listener) {
      listeners.push(listener);
    },
    receive(value) {
      for (const listener of listeners) listener(value);
    },
  });
})();";

/// Keeps the error of [`guard`] out of the console, where it would appear for almost every page.
const QUIETLY: &str = " document.addEventListener.call(window, 'error', \
    (event) => event.preventDefault(), { once: true });";

/// Ends a script before it does anything, unless the page belongs to one of these websites.
///
/// It has to come first in the script. Behind it, brackets in the code of a module could close whatever is
/// around them. Functions of that code exist before the first line runs, so no global name may be used here
/// except for those that nothing can replace: `location`, `document` and `window`.
pub(crate) fn guard(sites: &[UrlPattern]) -> String {
    guard_with(sites, "")
}

fn guard_with(sites: &[UrlPattern], last_words: &str) -> String {
    let sites = expressions(sites);
    format!(
        "if (!{sites}.some((site) => location.href.split('#', 1)[0].match(site))) \
         {{{last_words} throw 'This page is not for the module'; }}\n"
    )
}

/// The script, delayed until the page is as far as it wants.
pub(crate) fn scheduled(script: &str, run_at: RunAt) -> Cow<'_, str> {
    let wait = match run_at {
        RunAt::DocumentStart => return Cow::Borrowed(script),
        RunAt::DocumentIdle => {
            "const idle = () => requestIdleCallback(run);\n\
             if (document.readyState === 'complete') idle();\n\
             else addEventListener('load', idle, { once: true });"
        }
        _ => {
            "if (document.readyState !== 'loading') run();\n\
             else document.addEventListener('DOMContentLoaded', run, { once: true });"
        }
    };
    Cow::Owned(format!(
        "(() => {{\nconst run = () => {{\n{script}\n}};\n{wait}\n}})();"
    ))
}

/// The code for every page. It decides itself whether the page is one for the script.
pub(crate) fn isolated(script: &IsolatedScript) -> String {
    let [sites, matches] = &script.matches;
    let guard = guard_with(sites, QUIETLY);
    let matches = expressions(matches);
    let excludes = expressions(&script.excludes);
    let channel = CHANNEL.replace("MODULE", &text(&script.module));
    let code = scheduled(&script.script, script.run_at);
    format!(
        "{guard}(() => {{\n\
         if (window !== window.top) return;\n\
         const address = location.href.split('#', 1)[0];\n\
         const matches = (list) => list.some((pattern) => new RegExp(pattern).test(address));\n\
         if (!matches({matches}) || matches({excludes})) return;\n\
         {channel}\n\
         (() => {{\n{code}\n}})();\n\
         }})();"
    )
}

/// Hands a message to the isolated scripts of a module.
pub(crate) fn receive(json: &str) -> String {
    format!("globalThis.meow?.receive({json})")
}

pub(crate) fn insert_style(id: StyleId, css: &str) -> String {
    format!(
        "{{ const sheet = new CSSStyleSheet(); sheet.replaceSync({}); \
         document.adoptedStyleSheets.push(sheet); \
         (globalThis.meowStyles ??= new Map()).set({id}, sheet); }}",
        text(css)
    )
}

pub(crate) fn remove_style(id: StyleId) -> String {
    format!(
        "{{ const sheet = globalThis.meowStyles?.get({id}); \
         document.adoptedStyleSheets = document.adoptedStyleSheets.filter((other) => other !== sheet); }}"
    )
}

/// A JSON string is a valid JavaScript string.
fn text(text: &str) -> String {
    Value::from(text).to_string()
}

fn expressions(patterns: &[UrlPattern]) -> String {
    let expressions = patterns.iter().map(|pattern| expression(pattern.as_str()));
    Value::from_iter(expressions).to_string()
}

/// A regular expression for the addresses that [`UrlPattern::matches`] selects.
fn expression(pattern: &str) -> String {
    let Some((scheme, rest)) = pattern.split_once("://") else {
        return "^(https?|wss?|ftp|file)://".to_owned();
    };
    let (host, path) = match rest.split_once('/') {
        Some((host, path)) => (host, path),
        None => (rest, ""),
    };
    let scheme = match scheme {
        "*" => "(https?|wss?)".to_owned(),
        name => escape(name),
    };
    let host = match host.strip_prefix("*.") {
        Some(domain) => format!("([^/?#]*\\.)?{}", escape(&domain.to_ascii_lowercase())),
        None if host == "*" || host.is_empty() => "[^/?#]*".to_owned(),
        None => escape(&host.to_ascii_lowercase()),
    };
    let path: Vec<_> = path.split('*').map(escape).collect();
    format!("^{scheme}://{host}(:\\d+)?/{}$", path.join(".*"))
}

fn escape(text: &str) -> String {
    let mut escaped = String::new();
    for character in text.chars() {
        if !character.is_alphanumeric() && character.is_ascii() {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_in_a_script_comes_before_the_check_of_the_website() {
        let script = IsolatedScript {
            module: "probe".into(),
            script: "};})();})();})(); escaped(); (() => {(() => {(() => {const run = () => {"
                .into(),
            run_at: RunAt::DocumentEnd,
            matches: [
                ["https://a.b/*".parse().unwrap()].into(),
                [UrlPattern::all()].into(),
            ],
            excludes: [].into(),
        };
        let code = isolated(&script);
        let first = code.lines().next().unwrap();
        assert!(
            first.starts_with(r#"if (!["^https://a\\.b(:\\d+)?/.*$"].some("#),
            "{first}"
        );
        assert!(first.ends_with("throw 'This page is not for the module'; }"));
    }

    #[test]
    fn patterns_become_expressions() {
        assert_eq!(expression("<all_urls>"), "^(https?|wss?|ftp|file)://");
        assert_eq!(
            expression("*://*.Example.com/a*b"),
            r"^(https?|wss?)://([^/?#]*\.)?example\.com(:\d+)?/a.*b$"
        );
        assert_eq!(expression("https://a.b/x?y"), r"^https://a\.b(:\d+)?/x\?y$");
        assert_eq!(expression("file:///*"), r"^file://[^/?#]*(:\d+)?/.*$");
    }
}
