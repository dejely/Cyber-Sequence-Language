//! Event, window, alert, and correlation functions for recorded replay.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Value as Json, json};

use super::{Activation, RuntimeError, Session, Token, Value};
use crate::watch::InputEvent;

#[derive(Default)]
pub(super) struct ReplayState {
    alerts: HashMap<AlertKey, i64>,
    signals: HashMap<String, HashMap<Json, HashMap<String, Signal>>>,
}

struct Signal {
    line: usize,
    record: Rc<Json>,
}

#[derive(Eq, Hash, PartialEq)]
struct AlertKey {
    rule: String,
    identity: AlertIdentity,
}

#[derive(Eq, Hash, PartialEq)]
enum AlertIdentity {
    Explicit(String),
    Message { group: Json, message: String },
}

#[derive(Default)]
pub(super) struct AlertSettings {
    severity: Option<String>,
    tags: Vec<String>,
    deduplication_key: Option<String>,
    cooldown: Option<u32>,
}

impl Session {
    pub(in crate::watch) fn record_signals<'a>(
        &mut self,
        source: &str,
        event: &InputEvent,
        line: usize,
        rules: impl Iterator<Item = &'a str>,
    ) {
        if self.rank > 4 {
            return;
        }

        for rule in rules {
            let mut record = event.record(source);
            record["rule"] = json!(rule);
            let record = Rc::new(record);
            for (field, value) in event.fields.iter().filter(|(_, value)| !value.is_null()) {
                self.replay
                    .signals
                    .entry(field.clone())
                    .or_default()
                    .entry(value.clone())
                    .or_default()
                    .insert(
                        rule.to_owned(),
                        Signal {
                            line,
                            record: Rc::clone(&record),
                        },
                    );
            }
        }
    }
}

impl Activation {
    pub(super) fn invoke_replay(
        &mut self,
        name: &str,
        args: &[Value],
        site: &Token,
        replay: &mut ReplayState,
    ) -> Result<Json, RuntimeError> {
        let text = || match &args[0] {
            Value::String(value) => Ok(value.as_str()),
            _ => Err(RuntimeError::new(site, "Expected a string.")),
        };
        let nonblank = || {
            let value = text()?;
            if value.trim().is_empty() {
                return Err(RuntimeError::new(site, "Expected a nonblank string."));
            }
            Ok(value)
        };
        let current = self
            .matches
            .last()
            .expect("crossing event is in its window");
        Ok(match name {
            "eventKind" => current["kind"].clone(),
            "eventSource" => current["source"].clone(),
            "eventTime" => current["timestamp"].clone(),
            "eventField" => current["fields"][text()?].clone(),
            "hasField" => json!(current["fields"].get(text()?).is_some()),
            "windowCount" => json!(self.matches.len()),
            "groupKey" => self.summary["group_key"].clone(),
            "distinctCount" => {
                let field = text()?;
                let values: HashSet<_> = self
                    .matches
                    .iter()
                    .filter_map(|event| event_field(event, field))
                    .collect();
                json!(values.len())
            }
            "eventRate" => json!(self.matches.len() as f64 / f64::from(self.window)),
            "thresholdCrossed" => json!(true),
            "setSeverity" => {
                self.alert.severity = Some(nonblank()?.to_owned());
                Json::Null
            }
            "addAlertTag" => {
                let tag = nonblank()?;
                if !self.alert.tags.iter().any(|existing| existing == tag) {
                    self.alert.tags.push(tag.to_owned());
                }
                Json::Null
            }
            "deduplicateAlert" => {
                self.alert.deduplication_key = Some(nonblank()?.to_owned());
                Json::Null
            }
            "setCooldown" => {
                let Value::Number(seconds) = args[0] else {
                    return Err(cooldown_error(site));
                };
                if !(0.0..=f64::from(u32::MAX)).contains(&seconds) || seconds.fract() != 0.0 {
                    return Err(cooldown_error(site));
                }
                self.alert.cooldown = Some(seconds as u32);
                Json::Null
            }
            "alert" => self.emit_alert(nonblank()?, replay),
            "sameAccount" | "sameHost" => {
                let (a, b) = event_pair(args, site)?;
                let field = if name == "sameAccount" {
                    "account"
                } else {
                    "host"
                };
                json!(
                    event_field(a, field).is_some_and(|value| event_field(b, field) == Some(value))
                )
            }
            "occurredBefore" | "timeBetween" => {
                let (a, b) = event_pair(args, site)?;
                let a = timestamp(a).ok_or_else(|| event_error(site))?;
                let b = timestamp(b).ok_or_else(|| event_error(site))?;
                if name == "occurredBefore" {
                    json!(a < b)
                } else {
                    json!(a.abs_diff(b))
                }
            }
            "correlateBy" => {
                let field = text()?;
                let Some(signals) = event_field(current, field)
                    .and_then(|value| replay.signals.get(field)?.get(value))
                else {
                    return Ok(json!([]));
                };
                let mut signals: Vec<_> = signals.iter().collect();
                signals.sort_unstable_by_key(|(rule, signal)| (signal.line, *rule));
                json!(
                    signals
                        .iter()
                        .map(|(_, signal)| signal.record.as_ref())
                        .collect::<Vec<_>>()
                )
            }
            _ => unreachable!("registered ranked operation"),
        })
    }

    pub(super) fn emit_alert(&mut self, message: &str, replay: &mut ReplayState) -> Json {
        if self.alert.deduplication_key.is_some() || self.alert.cooldown.is_some() {
            let rule = self.summary["rule"]
                .as_str()
                .expect("trigger rule name")
                .to_owned();
            let identity = match &self.alert.deduplication_key {
                Some(key) => AlertIdentity::Explicit(key.clone()),
                None => AlertIdentity::Message {
                    group: self.summary["group_key"].clone(),
                    message: message.to_owned(),
                },
            };
            let key = AlertKey { rule, identity };
            let now = timestamp(&self.summary).expect("trigger timestamp");
            if replay.alerts.get(&key).is_some_and(|previous| {
                self.alert
                    .cooldown
                    .is_none_or(|seconds| now.abs_diff(*previous) < u64::from(seconds))
            }) {
                return Json::Null;
            }
            replay.alerts.insert(key, now);
        }

        let mut record = self.summary.clone();
        record
            .as_object_mut()
            .expect("trigger summary object")
            .remove("target");
        record["message"] = json!(message);
        if let Some(severity) = &self.alert.severity {
            record["severity"] = json!(severity);
        }
        if !self.alert.tags.is_empty() {
            record["tags"] = json!(self.alert.tags);
        }
        if let Some(key) = &self.alert.deduplication_key {
            record["deduplication_key"] = json!(key);
        }
        self.emit("alert", record)
    }
}

fn event_field<'a>(event: &'a Json, field: &str) -> Option<&'a Json> {
    event["fields"].get(field).filter(|value| !value.is_null())
}

fn timestamp(event: &Json) -> Option<i64> {
    event["timestamp"].as_i64()
}

fn event_pair<'a>(args: &'a [Value], site: &Token) -> Result<(&'a Json, &'a Json), RuntimeError> {
    match (&args[0], &args[1]) {
        (Value::Data(a), Value::Data(b)) if a["fields"].is_object() && b["fields"].is_object() => {
            Ok((a, b))
        }
        _ => Err(event_error(site)),
    }
}

fn event_error(site: &Token) -> RuntimeError {
    RuntimeError::new(site, "Expected two replay event objects.")
}

fn cooldown_error(site: &Token) -> RuntimeError {
    RuntimeError::new(
        site,
        "Cooldown must be a nonnegative 32-bit unsigned integer.",
    )
}
