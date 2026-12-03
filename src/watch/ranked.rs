//! Trigger-local native functions and replay-session simulation records.

mod replay;

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, Write};
use std::rc::Rc;

use serde_json::{Value as Json, json};

use crate::environment::SharedEnvironment;
use crate::evaluator::{Interpreter, RuntimeError};
use crate::function::{Callable, NativeFunction};
use crate::stmt::{AbilityDecl, AbilityStep, Stmt};
use crate::token::Token;
use crate::value::Value;

use super::policy::{Change, Grants, Policy, ability_denial, has_grant};
use super::write_record;

pub(super) struct Session {
    rank: u8,
    policy: Policy,
    grants: Grants,
    abilities: HashMap<String, Rc<AbilityDecl>>,
    decisions: Vec<Json>,
    records: HashMap<String, Json>,
    next_id: u64,
    replay: replay::ReplayState,
}

impl Session {
    pub(super) fn new(
        rank: u8,
        policy: Policy,
        grants: Grants,
        abilities: HashMap<String, Rc<AbilityDecl>>,
    ) -> Self {
        Self {
            rank,
            policy,
            grants,
            abilities,
            decisions: Vec::new(),
            records: HashMap::new(),
            next_id: 1,
            replay: replay::ReplayState::default(),
        }
    }

    fn change_effect(&self, change: &Change) -> Json {
        change.effect(&self.grants, self.abilities.values().map(Rc::as_ref))
    }

    fn record_decision(&mut self, operation: &str, context: Json, denial: Option<&str>) -> Json {
        let decision = json!({
            "step": "authorization_decision",
            "id": self.decisions.len() + 1,
            "operation": operation,
            "rank": self.rank,
            "context": context,
            "allowed": denial.is_none(),
            "reason": denial.unwrap_or_else(|| {
                if operation == "applyApprovedPolicy" {
                    "The active target has policy:apply and the host approved this change ID."
                } else {
                    "The required target and capability are granted."
                }
            }),
        });
        self.decisions.push(decision.clone());
        decision
    }
}

struct Activation {
    session: Rc<RefCell<Session>>,
    summary: Json,
    matches: Vec<Json>,
    window: u32,
    ability: Rc<AbilityDecl>,
    chain: Vec<Rc<AbilityDecl>>,
    output: Vec<Json>,
    containment_reason: Option<String>,
    containment_id: Option<String>,
    alert: replay::AlertSettings,
}

#[derive(Clone, Copy)]
struct Operation {
    name: &'static str,
    rank: u8,
    arity: usize,
}

const FUNCTIONS: &[(&str, u8, usize)] = &[
    ("eventKind", 9, 0),
    ("eventSource", 9, 0),
    ("eventTime", 9, 0),
    ("eventField", 9, 1),
    ("hasField", 9, 1),
    ("windowCount", 8, 0),
    ("groupKey", 8, 0),
    ("distinctCount", 8, 1),
    ("eventRate", 8, 0),
    ("thresholdCrossed", 8, 0),
    ("alert", 7, 1),
    ("setSeverity", 7, 1),
    ("addAlertTag", 7, 1),
    ("deduplicateAlert", 7, 1),
    ("setCooldown", 7, 1),
    ("inspect", 6, 0),
    ("triggerSummary", 6, 0),
    ("matchedEvents", 6, 0),
    ("eventTimeline", 6, 0),
    ("exportReport", 6, 0),
    ("runAbility", 5, 1),
    ("abilityExists", 5, 1),
    ("abilityInputs", 5, 1),
    ("validateAbility", 5, 1),
    ("previewAbility", 5, 1),
    ("sameAccount", 4, 2),
    ("sameHost", 4, 2),
    ("occurredBefore", 4, 2),
    ("timeBetween", 4, 2),
    ("correlateBy", 4, 1),
    ("targetInfo", 3, 0),
    ("isolate", 3, 0),
    ("previewImpact", 3, 0),
    ("recordContainmentReason", 3, 1),
    ("cancelContainmentIntent", 3, 1),
    ("listApprovedResponses", 2, 0),
    ("previewResponse", 2, 1),
    ("execute", 2, 0),
    ("responseResult", 2, 1),
    ("cancelResponseIntent", 2, 1),
    ("openIncident", 1, 0),
    ("attachEvidence", 1, 2),
    ("requestReview", 1, 1),
    ("escalateIncident", 1, 1),
    ("closeIncident", 1, 1),
    ("listGrants", 0, 1),
    ("reviewPolicy", 0, 0),
    ("simulatePolicyChange", 0, 1),
    ("applyApprovedPolicy", 0, 1),
    ("auditDecision", 0, 1),
];

struct RankedFunction {
    operation: Operation,
    activation: Rc<RefCell<Activation>>,
}

impl Callable for RankedFunction {
    fn arity(&self) -> usize {
        self.operation.arity
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter<'_>,
        args: Vec<Value>,
        site: &Token,
    ) -> Result<Value, RuntimeError> {
        self.activation
            .borrow_mut()
            .invoke(self.operation, &args, site)
            .map(Value::from_json)
    }
}

impl fmt::Display for RankedFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<native fn {}>", self.operation.name)
    }
}

pub(super) fn run(
    ability: Rc<AbilityDecl>,
    summary: Json,
    matches: Vec<Json>,
    window: u32,
    session: &Rc<RefCell<Session>>,
    output: &mut impl Write,
) -> io::Result<()> {
    let denial = {
        let mut state = session.borrow_mut();
        let denial = ability_denial(&state.grants, &ability);
        let decision = state.record_decision("watch", ability_context(&ability), denial.as_deref());
        if denial.is_some() {
            write_record(output, &decision)?;
        }
        denial
    };
    if let Some(reason) = denial {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, reason));
    }

    let mut execution = AbilityExecution::new(
        Rc::clone(&ability),
        summary,
        matches,
        window,
        Rc::clone(session),
        Vec::new(),
    );
    for step in &ability.steps {
        let result = execution.step(step);
        for record in execution.activation.borrow_mut().output.drain(..) {
            write_record(output, &record)?;
        }
        result.map_err(|error| io::Error::other(error.to_string()))?;
    }
    Ok(())
}

struct AbilityExecution {
    activation: Rc<RefCell<Activation>>,
    interpreter: Interpreter<'static>,
    scope: SharedEnvironment,
}

impl AbilityExecution {
    fn new(
        ability: Rc<AbilityDecl>,
        mut summary: Json,
        matches: Vec<Json>,
        window: u32,
        session: Rc<RefCell<Session>>,
        mut chain: Vec<Rc<AbilityDecl>>,
    ) -> Self {
        summary["target"] = json!(ability.target);
        chain.push(Rc::clone(&ability));
        let activation = Rc::new(RefCell::new(Activation {
            session,
            summary,
            matches,
            window,
            ability,
            chain,
            output: Vec::new(),
            containment_reason: None,
            containment_id: None,
            alert: replay::AlertSettings::default(),
        }));
        let interpreter = Interpreter::default();
        let scope = interpreter.child_scope();
        {
            let mut bindings = scope.borrow_mut();
            bindings.define("get", Value::Callable(Rc::new(NativeFunction::Get)));
            for &(name, rank, arity) in FUNCTIONS {
                let operation = Operation { name, rank, arity };
                bindings.define(
                    operation.name,
                    Value::Callable(Rc::new(RankedFunction {
                        operation,
                        activation: Rc::clone(&activation),
                    })),
                );
            }
        }
        Self {
            activation,
            interpreter,
            scope,
        }
    }

    fn step(&mut self, step: &AbilityStep) -> Result<(), RuntimeError> {
        let mut activation = self.activation.borrow_mut();
        activation.check_active_grant("ability step", None)?;
        match step {
            AbilityStep::Alert(message) => {
                let session = Rc::clone(&activation.session);
                activation.emit_alert(message, &mut session.borrow_mut().replay);
            }
            AbilityStep::Inspect | AbilityStep::Isolate | AbilityStep::Execute => {
                let mut record = activation.summary.clone();
                let name = match step {
                    AbilityStep::Inspect => "inspect",
                    AbilityStep::Isolate => "isolate",
                    AbilityStep::Execute => "execute",
                    _ => unreachable!("bare ability step"),
                };
                if !matches!(step, AbilityStep::Inspect) {
                    record["simulated"] = json!(true);
                }
                activation.emit(name, record);
            }
            AbilityStep::Statement(statement) => {
                drop(activation);
                let _ = self
                    .interpreter
                    .execute_block(std::slice::from_ref(statement), Rc::clone(&self.scope))?;
            }
        }
        Ok(())
    }
}

fn ability_context(ability: &AbilityDecl) -> Json {
    json!({
        "name": ability.name.lexeme(),
        "target": ability.target,
        "capability": ability.capability,
    })
}

fn preview_step(step: &AbilityStep) -> Json {
    match step {
        AbilityStep::Alert(message) => json!({ "step": "alert", "message": message }),
        AbilityStep::Inspect => json!({ "step": "inspect" }),
        AbilityStep::Isolate => json!({ "step": "isolate" }),
        AbilityStep::Execute => json!({ "step": "execute" }),
        AbilityStep::Statement(Stmt::Var {
            name, initializer, ..
        }) => json!({
            "step": "var",
            "name": name.lexeme(),
            "postfix": initializer.as_ref().map(ToString::to_string),
        }),
        AbilityStep::Statement(Stmt::Expression(expression)) => {
            json!({ "step": "expression", "postfix": expression.to_string() })
        }
        AbilityStep::Statement(_) => unreachable!("parsed ability statement"),
    }
}

fn nonblank_text<'a>(value: &'a Value, site: &Token) -> Result<&'a str, RuntimeError> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Ok(text),
        _ => Err(RuntimeError::new(site, "Expected a nonblank string.")),
    }
}

// IDs are session-local. Every read or mutation checks both target and record kind.
fn scoped_record<'a>(
    records: &'a mut HashMap<String, Json>,
    id: &str,
    target: &str,
    kind: &str,
) -> Option<&'a mut Json> {
    if !id
        .strip_prefix(kind)
        .is_some_and(|suffix| suffix.starts_with('-'))
    {
        return None;
    }
    records
        .get_mut(id)
        .filter(|record| record["target"] == target)
}

impl Activation {
    fn invoke(
        &mut self,
        operation: Operation,
        args: &[Value],
        site: &Token,
    ) -> Result<Json, RuntimeError> {
        self.check_active_grant(operation.name, Some(site))?;
        let session = Rc::clone(&self.session);
        let mut state = session.borrow_mut();
        if state.rank > operation.rank {
            let reason = format!(
                "{} requires Sequence {} or a stronger rank.",
                operation.name, operation.rank
            );
            self.record_decision(
                &mut state,
                operation.name,
                ability_context(&self.ability),
                Some(&reason),
            );
            return Err(RuntimeError::new(site, reason));
        }

        let first = || nonblank_text(&args[0], site);
        if operation.name == "runAbility" {
            drop(state);
            self.run_ability(first()?, site)?;
            return Ok(Json::Null);
        }

        let target = state.policy.targets.get(&self.ability.target);
        Ok(match operation.name {
            "inspect" => self.emit("inspection", self.summary.clone()),
            "triggerSummary" => self.summary.clone(),
            // Replay already processes each source in timestamp order, including ties.
            "matchedEvents" | "eventTimeline" => json!(self.matches),
            "exportReport" => self.emit(
                "report",
                json!({
                    "target": self.ability.target, "trigger": self.summary, "events": self.matches
                }),
            ),
            "abilityExists" => json!(state.abilities.contains_key(first()?)),
            "abilityInputs" => state
                .abilities
                .get(first()?)
                .map_or(Json::Null, |ability| ability_context(ability)),
            "validateAbility" => {
                let name = first()?;
                let (context, denial) = match state.abilities.get(name) {
                    Some(ability) => (
                        ability_context(ability),
                        ability_denial(&state.grants, ability),
                    ),
                    None => (
                        json!({ "name": name }),
                        Some(format!("Unknown ability '{name}'.")),
                    ),
                };
                self.record_decision(&mut state, operation.name, context, denial.as_deref());
                json!(denial.is_none())
            }
            "previewAbility" => state.abilities.get(first()?).map_or(Json::Null, |ability| {
                let mut preview = ability_context(ability);
                preview["authorized"] = json!(ability_denial(&state.grants, ability).is_none());
                preview["steps"] =
                    json!(ability.steps.iter().map(preview_step).collect::<Vec<_>>());
                preview
            }),
            "targetInfo" => json!({
                "target": self.ability.target, "metadata": target.map(|target| &target.metadata)
            }),
            "previewImpact" => json!({
                "target": self.ability.target, "impact": target.map(|target| &target.containment_impact)
            }),
            "listApprovedResponses" => json!(
                target
                    .into_iter()
                    .flat_map(|target| target.responses.keys())
                    .collect::<Vec<_>>()
            ),
            "previewResponse" => {
                let name = first()?;
                let steps = target
                    .and_then(|target| target.responses.get(name))
                    .ok_or_else(|| {
                        RuntimeError::new(
                            site,
                            format!("Response {name:?} is not approved for this target."),
                        )
                    })?;
                json!({ "target": self.ability.target, "name": name, "steps": steps })
            }
            "isolate" => {
                let mut record = self.summary.clone();
                record["status"] = json!("pending");
                record["result"] = json!("simulated");
                record["reason"] = json!(self.containment_reason);
                let id = self.insert(&mut state, "containment", "simulated_isolate", record);
                self.containment_id = Some(id.clone());
                json!(id)
            }
            "recordContainmentReason" => {
                let reason = first()?;
                self.containment_reason = Some(reason.to_owned());
                if let Some(id) = &self.containment_id
                    && let Some(record) =
                        scoped_record(&mut state.records, id, &self.ability.target, "containment")
                    && record["status"] == "pending"
                {
                    record["reason"] = json!(reason);
                    self.emit("containment_updated", record.clone());
                }
                Json::Null
            }
            "execute" => {
                let response = target.and_then(|target| {
                    target
                        .default_response
                        .as_ref()
                        .map(|name| json!({ "name": name, "steps": target.responses[name] }))
                });
                if response.is_none() {
                    return Err(RuntimeError::new(
                        site,
                        "This target has no approved default response.",
                    ));
                }
                let mut record = self.summary.clone();
                record["status"] = json!("pending");
                record["result"] = json!("simulated");
                record["response"] = json!(response);
                json!(self.insert(&mut state, "response", "simulated_execute", record))
            }
            "responseResult" => scoped_record(
                &mut state.records,
                first()?,
                &self.ability.target,
                "response",
            )
            .map_or(Json::Null, |record| record.clone()),
            "cancelContainmentIntent" => json!(self.cancel(&mut state, first()?, "containment")),
            "cancelResponseIntent" => json!(self.cancel(&mut state, first()?, "response")),
            "openIncident" => {
                let mut record = self.summary.clone();
                record["status"] = json!("open");
                record["evidence"] = json!([]);
                json!(self.insert(&mut state, "incident", "incident_opened", record))
            }
            "attachEvidence" => {
                let evidence = args[1]
                    .to_json()
                    .ok_or_else(|| RuntimeError::new(site, "Evidence must be data."))?;
                json!(self.update_incident(&mut state, first()?, None, Some(evidence)))
            }
            "requestReview" => {
                json!(self.update_incident(&mut state, first()?, Some("in_review"), None))
            }
            "escalateIncident" => {
                json!(self.update_incident(&mut state, first()?, Some("escalated"), None))
            }
            "closeIncident" => {
                json!(self.update_incident(&mut state, first()?, Some("closed"), None))
            }
            "listGrants" => json!(
                state
                    .grants
                    .get(first()?)
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
            ),
            "reviewPolicy" => json!({
                "rank": state.rank,
                "grants": state.grants,
                "approvedChanges": state.policy.approved_changes.keys().collect::<Vec<_>>(),
            }),
            "simulatePolicyChange" => {
                let change: Change = match &args[0] {
                    Value::String(text) => serde_json::from_str(text),
                    value => serde_json::from_value(value.to_json().unwrap_or(Json::Null)),
                }
                .map_err(|error| {
                    RuntimeError::new(site, format!("Invalid policy change: {error}"))
                })?;
                change
                    .validate()
                    .map_err(|reason| RuntimeError::new(site, reason))?;
                state.change_effect(&change)
            }
            "applyApprovedPolicy" => self.apply_change(&mut state, first()?, site)?,
            "auditDecision" => match args[0] {
                Value::Number(id) if id >= 1.0 && id.fract() == 0.0 => state
                    .decisions
                    .get(id as usize - 1)
                    .cloned()
                    .unwrap_or(Json::Null),
                _ => {
                    return Err(RuntimeError::new(
                        site,
                        "Expected a positive integer decision ID.",
                    ));
                }
            },
            _ => return self.invoke_replay(operation.name, args, site, &mut state.replay),
        })
    }

    fn check_active_grant(
        &mut self,
        operation: &str,
        site: Option<&Token>,
    ) -> Result<(), RuntimeError> {
        let session = Rc::clone(&self.session);
        let mut state = session.borrow_mut();
        if let Some(reason) = ability_denial(&state.grants, &self.ability) {
            self.record_decision(
                &mut state,
                operation,
                ability_context(&self.ability),
                Some(&reason),
            );
            return Err(RuntimeError::new(
                site.unwrap_or(&self.ability.name),
                reason,
            ));
        }
        Ok(())
    }

    fn run_ability(&mut self, name: &str, site: &Token) -> Result<(), RuntimeError> {
        const MAX_ABILITY_DEPTH: usize = 32;

        let session = Rc::clone(&self.session);
        let ability = {
            let mut state = session.borrow_mut();
            let ability = state.abilities.get(name).cloned();
            let (context, denial) = match &ability {
                None => (
                    json!({ "name": name }),
                    Some(format!("Unknown ability '{name}'.")),
                ),
                Some(ability) => {
                    let denial = ability_denial(&state.grants, ability).or_else(|| {
                        if self.chain.iter().any(|active| Rc::ptr_eq(active, ability)) {
                            Some(format!("Recursive ability call to '{name}'."))
                        } else if self.chain.len() >= MAX_ABILITY_DEPTH {
                            Some(format!(
                                "Maximum ability depth ({MAX_ABILITY_DEPTH}) exceeded."
                            ))
                        } else {
                            None
                        }
                    });
                    (ability_context(ability), denial)
                }
            };
            self.record_decision(&mut state, "runAbility", context, denial.as_deref());
            if let Some(reason) = denial {
                return Err(RuntimeError::new(site, reason));
            }
            ability.expect("authorized ability exists")
        };

        let mut execution = AbilityExecution::new(
            Rc::clone(&ability),
            self.summary.clone(),
            self.matches.clone(),
            self.window,
            session,
            self.chain.clone(),
        );
        for step in &ability.steps {
            let result = execution.step(step);
            self.output
                .append(&mut execution.activation.borrow_mut().output);
            result?;
        }
        Ok(())
    }

    fn apply_change(
        &mut self,
        state: &mut Session,
        id: &str,
        site: &Token,
    ) -> Result<Json, RuntimeError> {
        let context = json!({
            "target": self.ability.target,
            "capability": "policy:apply",
            "changeId": id,
        });
        let denial = if !has_grant(&state.grants, &self.ability.target, "policy:apply") {
            Some(
                "Applying a policy change requires a policy:apply grant for the active target."
                    .to_owned(),
            )
        } else if !state.policy.approved_changes.contains_key(id) {
            Some(format!("No pending approved policy change '{id}'."))
        } else {
            None
        };
        self.record_decision(state, "applyApprovedPolicy", context, denial.as_deref());
        if let Some(reason) = denial {
            return Err(RuntimeError::new(site, reason));
        }
        let change = state
            .policy
            .approved_changes
            .remove(id)
            .expect("checked approval");
        let effect = state.change_effect(&change);
        change.apply(&mut state.grants);
        self.emit("policy_change", json!({ "changeId": id, "effect": effect }));
        Ok(effect)
    }

    fn record_decision(
        &mut self,
        state: &mut Session,
        operation: &str,
        context: Json,
        denial: Option<&str>,
    ) {
        self.output
            .push(state.record_decision(operation, context, denial));
    }

    fn emit(&mut self, step: &str, mut record: Json) -> Json {
        record["step"] = json!(step);
        self.output.push(record.clone());
        record
    }

    fn insert(&mut self, state: &mut Session, kind: &str, step: &str, mut record: Json) -> String {
        let id = format!("{kind}-{}", state.next_id);
        state.next_id += 1;
        record["id"] = json!(id);
        state.records.insert(id.clone(), self.emit(step, record));
        id
    }

    fn cancel(&mut self, state: &mut Session, id: &str, kind: &str) -> bool {
        let Some(record) = scoped_record(&mut state.records, id, &self.ability.target, kind)
            .filter(|record| record["status"] == "pending")
        else {
            return false;
        };
        record["status"] = json!("canceled");
        self.emit("intent_canceled", record.clone());
        true
    }

    fn update_incident(
        &mut self,
        state: &mut Session,
        id: &str,
        status: Option<&str>,
        evidence: Option<Json>,
    ) -> bool {
        let Some(record) = scoped_record(&mut state.records, id, &self.ability.target, "incident")
            .filter(|record| record["status"] != "closed")
        else {
            return false;
        };
        if let Some(status) = status {
            let allowed = match status {
                "in_review" => record["status"] == "open",
                "escalated" => record["status"] == "open" || record["status"] == "in_review",
                "closed" => true,
                _ => unreachable!("known incident status"),
            };
            if !allowed {
                return false;
            }
            record["status"] = json!(status);
        }
        if let Some(evidence) = evidence {
            record["evidence"]
                .as_array_mut()
                .expect("incident evidence array")
                .push(evidence);
        }
        self.emit("incident_updated", record.clone());
        true
    }
}
