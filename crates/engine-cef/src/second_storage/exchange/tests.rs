use super::*;

fn domain(host: &str) -> Domain {
    Domain::of_host(host)
}

fn cookie(host: &str, value: &str, end: f64) -> Value {
    json!({ "name": "a", "value": value, "domain": host, "path": "/", "expires": end })
}

fn page(origin: &str) -> Page {
    Page {
        origin: origin.to_owned(),
        items: vec![("a".to_owned(), "b".to_owned())],
        ..Page::default()
    }
}

fn reading(cookies: &[Value]) -> Reading {
    let mut reading = Reading {
        domains: vec![domain("a.example"), domain("b.example")],
        extent: Extent::Changes,
        found: BTreeMap::new(),
    };
    reading.add_cookies(cookies);
    reading.add_page(&domain("a.example"), page("https://a.example"));
    reading
}

#[test]
fn only_websites_that_changed_are_read_again() {
    let before = [
        cookie("a.example", "1", 1210.0),
        cookie("www.b.example", "1", 0.0),
    ];
    let digests: BTreeMap<_, _> = reading(&before).digests().collect();
    let changed = |cookies: &[Value], databases: &[&str]| {
        let databases = databases.iter().map(|&origin| origin.to_owned()).collect();
        reading(cookies).keep_changed(&digests, &databases)
    };
    assert_eq!(changed(&before, &[]), []);
    let extended = [cookie("a.example", "1", 1700.0), before[1].clone()];
    assert_eq!(changed(&extended, &[]), []);
    let renewed = [before[0].clone(), cookie("www.b.example", "2", 0.0)];
    assert_eq!(changed(&renewed, &[]), [domain("b.example")]);
    assert_eq!(
        changed(&before, &["https://a.example"]),
        [domain("a.example")]
    );
}

#[test]
fn only_kept_websites_keep_something() {
    let places = ["https://a.example/", "https://b.example/"];
    let places = places
        .iter()
        .filter_map(|origin| Place::of_page(origin))
        .collect();
    let cookies = [
        cookie("a.example", "1", 0.0),
        cookie("stray.example", "1", 0.0),
    ];
    let steps = removals(&places, &cookies, &[domain("a.example")]);
    let commands: Vec<_> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Command {
                method, parameters, ..
            } => Some((*method, parameters)),
            _ => None,
        })
        .collect();
    assert_eq!(commands.len(), 3);
    assert_eq!(commands[0].1["origin"], "https://b.example");
    assert_eq!(commands[1].1["domain"], "stray.example");
    assert_eq!(commands[2].0, "Network.clearBrowserCache");
    assert_eq!(checks(&places, &[domain("a.example")]).len(), 1);
}

/// A connection that is signed in would bring them back.
#[test]
fn passwords_go_before_the_connections() {
    let steps = Exchange::replace(Vec::new(), Vec::new(), true).steps;
    let place = |wanted: fn(&Step) -> bool| steps.iter().position(wanted).unwrap();
    let passwords = place(|step| matches!(step, Step::ForgetPasswords));
    let connections = place(|step| matches!(step, Step::Disconnect));
    let cookies = place(|step| matches!(step, Step::ListCookies(CookieUse::Clear)));
    assert!(passwords < connections && connections < cookies);
}

#[test]
fn data_returns_as_it_was_read() {
    let mut reading = reading(&[cookie("a.example", "1", 0.0)]);
    reading
        .found
        .retain(|known, _| *known == domain("a.example"));
    let data = reading.into_data();
    let steps = additions(&data[0]);
    assert!(matches!(
        &steps[0],
        Step::Command {
            method: "Network.setCookie",
            ..
        }
    ));
    let Step::Visit {
        origin,
        script: Script::Write(stored),
    } = &steps[1]
    else {
        panic!("the page is missing");
    };
    assert_eq!(origin, "https://a.example");
    assert!(stored.contains(r#"[["a","b"]]"#));
    assert_eq!(steps.len(), 2);
}
