//! Filter rules of modules, which the browser applies without asking the module.

mod address;

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use meow_module_api::{
    Error, Result,
    network::{HeaderChange, Request, RequestAction, ResourceKind, Rule, RuleAction},
};

use self::address::AddressFilter;
pub(crate) use self::address::RequestAddress;
use super::allowance::Kept;

/// All rules of one module, by the name of their set.
#[derive(Clone, Default)]
pub(crate) struct Rules(BTreeMap<String, Arc<RuleSet>>);

/// The rules that a module sets together.
pub(crate) struct RuleSet {
    rules: Vec<PreparedRule>,
    /// Positions of the rules for one domain, so that long lists cost no time elsewhere.
    by_domain: HashMap<String, Vec<usize>>,
    others: Vec<usize>,
    changes_responses: bool,
    _kept: Kept,
}

struct PreparedRule {
    rule: Rule,
    address: AddressFilter,
}

/// Which matching rule wins, the greatest first: priority, then the kind of action.
type Rank = (u32, Reverse<u8>);

impl RuleSet {
    pub(crate) fn new(rules: Vec<Rule>, kept: Kept) -> Result<Self> {
        let mut set = Self {
            rules: Vec::with_capacity(rules.len()),
            by_domain: HashMap::new(),
            others: Vec::new(),
            changes_responses: false,
            _kept: kept,
        };
        for (index, rule) in rules.into_iter().enumerate() {
            check(&rule.action)?;
            set.changes_responses |= matches!(rule.action, RuleAction::ResponseHeaders(_));
            let address = AddressFilter::new(&rule.condition.url, rule.condition.case_sensitive);
            match address.domain() {
                Some(domain) => set.by_domain.entry(domain).or_default().push(index),
                None => set.others.push(index),
            }
            set.rules.push(PreparedRule { rule, address });
        }
        Ok(set)
    }

    /// The rules that can match a host.
    fn candidates<'a>(&'a self, host: &str) -> impl Iterator<Item = &'a PreparedRule> {
        let parents = host
            .match_indices('.')
            .filter_map(|(dot, _)| host.get(dot + 1..));
        let domains = std::iter::once(host).chain(parents);
        let own = domains
            .filter_map(|domain| self.by_domain.get(domain))
            .flatten();
        own.chain(&self.others)
            .filter_map(|index| self.rules.get(*index))
    }
}

/// Refuses what would have no effect.
fn check(action: &RuleAction) -> Result<()> {
    match action {
        RuleAction::Redirect(address) if !is_web_address(address) => {
            Err(Error::invalid("a rule can only redirect to a web address"))
        }
        RuleAction::ResponseHeaders(changes) if !changes.iter().all(adds_policy) => {
            Err(Error::unsupported(
                "changing headers of responses other than adding a Content-Security-Policy",
            ))
        }
        _ => Ok(()),
    }
}

fn is_web_address(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

fn adds_policy(change: &HeaderChange) -> bool {
    matches!(change, HeaderChange::Append { name, .. }
        if name.eq_ignore_ascii_case("Content-Security-Policy"))
}

impl Rules {
    /// Replaces the set of this name. An empty one removes it.
    pub(crate) fn set(&mut self, name: &str, rules: RuleSet) {
        if rules.rules.is_empty() {
            self.0.remove(name);
        } else {
            self.0.insert(name.to_owned(), Arc::new(rules));
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn change_responses(&self) -> bool {
        self.0.values().any(|set| set.changes_responses)
    }

    /// What the rules do with a request.
    pub(crate) fn on_request(
        &self,
        request: &Request<'_>,
        address: &RequestAddress<'_>,
    ) -> RequestAction {
        let winners = self.winners(request, address, |action| match action {
            RuleAction::ResponseHeaders(_) => false,
            RuleAction::UpgradeScheme => upgraded(request.url).is_some(),
            // Otherwise a rule that matches its own target would never end.
            RuleAction::Redirect(target) => target != request.url,
            _ => true,
        });
        let mut changes = Vec::new();
        for action in winners {
            match action {
                RuleAction::Block => return RequestAction::Block,
                RuleAction::UpgradeScheme => {
                    return upgraded(request.url)
                        .map_or(RequestAction::Allow, RequestAction::Redirect);
                }
                RuleAction::Redirect(target) => return RequestAction::Redirect(target.clone()),
                RuleAction::RequestHeaders(more) => changes.extend_from_slice(more),
                _ => return RequestAction::Allow,
            }
        }
        if changes.is_empty() {
            RequestAction::Allow
        } else {
            RequestAction::ModifyHeaders(changes)
        }
    }

    /// How the rules change the headers of the response to a request.
    pub(crate) fn on_response(
        &self,
        request: &Request<'_>,
        address: &RequestAddress<'_>,
    ) -> Vec<HeaderChange> {
        let winners = self.winners(request, address, |action| {
            matches!(action, RuleAction::Allow | RuleAction::ResponseHeaders(_))
        });
        let mut changes = Vec::new();
        for action in winners {
            match action {
                RuleAction::ResponseHeaders(more) => changes.extend_from_slice(more),
                _ => return Vec::new(),
            }
        }
        changes
    }

    /// The actions of the matching rules with the highest rank.
    fn winners<'a>(
        &'a self,
        request: &Request<'_>,
        address: &RequestAddress<'_>,
        applies: impl Fn(&RuleAction) -> bool,
    ) -> Vec<&'a RuleAction> {
        let mut best: Option<Rank> = None;
        let mut winners = Vec::new();
        for prepared in self.0.values().flat_map(|set| set.candidates(request.host)) {
            let action = &prepared.rule.action;
            let rank = (prepared.rule.priority, Reverse(order(action)));
            if best.is_some_and(|best| rank < best)
                || !applies(action)
                || !prepared.matches(request, address)
            {
                continue;
            }
            if best.is_none_or(|best| rank > best) {
                best = Some(rank);
                winners.clear();
            }
            winners.push(action);
        }
        winners
    }
}

const fn order(action: &RuleAction) -> u8 {
    match action {
        RuleAction::Allow => 0,
        RuleAction::Block => 1,
        RuleAction::UpgradeScheme => 2,
        RuleAction::Redirect(_) => 3,
        _ => 4,
    }
}

/// The address with encryption, if it has none.
fn upgraded(address: &str) -> Option<String> {
    if let Some(rest) = address.strip_prefix("http://") {
        return Some(format!("https://{rest}"));
    }
    Some(format!("wss://{}", address.strip_prefix("ws://")?))
}

impl PreparedRule {
    fn matches(&self, request: &Request<'_>, address: &RequestAddress<'_>) -> bool {
        let condition = &self.rule.condition;
        let fits_kind = if condition.kinds.is_empty() {
            request.kind != ResourceKind::Document
        } else {
            condition.kinds.contains(&request.kind)
        };
        let comes_from = |domains: &[String]| {
            let host = request.initiator_host.unwrap_or_default();
            domains.iter().any(|domain| is_within(host, domain))
        };
        let methods = &condition.methods;
        fits_kind
            && !condition.excluded_kinds.contains(&request.kind)
            && condition
                .third_party
                .is_none_or(|third_party| third_party == request.third_party)
            && (methods.is_empty() || methods.iter().any(|method| method == request.method))
            && (condition.initiators.is_empty() || comes_from(&condition.initiators))
            && !comes_from(&condition.excluded_initiators)
            && self.address.matches(address)
    }
}

/// Whether the host is this domain or one below it.
fn is_within(host: &str, domain: &str) -> bool {
    let Some(start) = host.len().checked_sub(domain.len()) else {
        return false;
    };
    let ends_with_domain = host
        .get(start..)
        .is_some_and(|end| end.eq_ignore_ascii_case(domain));
    ends_with_domain && (start == 0 || host.as_bytes().get(start - 1) == Some(&b'.'))
}

#[cfg(test)]
mod tests;
