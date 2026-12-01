//! Effective replay grants and host-approved changes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::stmt::{AbilityDecl, valid_grant_name};

pub(super) type Grants = BTreeMap<String, BTreeSet<String>>;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Policy {
    pub(super) targets: BTreeMap<String, Target>,
    pub(super) approved_changes: BTreeMap<String, Change>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Target {
    pub(super) metadata: BTreeMap<String, Json>,
    pub(super) containment_impact: BTreeMap<String, Json>,
    pub(super) responses: BTreeMap<String, Vec<String>>,
    pub(super) default_response: Option<String>,
}

impl Policy {
    pub(super) fn load(path: &str) -> Result<Self, String> {
        let file =
            std::fs::File::open(path).map_err(|error| format!("Policy {path:?}: {error}"))?;
        let policy: Self =
            serde_json::from_reader(file).map_err(|error| format!("Policy {path:?}: {error}"))?;
        policy
            .validate()
            .map_err(|error| format!("Policy {path:?}: {error}"))?;
        Ok(policy)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, target) in &self.targets {
            if name.trim().is_empty() || target.responses.keys().any(|name| name.trim().is_empty())
            {
                return Err("target and response names must be nonblank.".into());
            }
            if let Some(response) = &target.default_response
                && !target.responses.contains_key(response)
            {
                return Err(format!(
                    "target {name:?} has an unapproved default response {response:?}."
                ));
            }
        }
        for (id, change) in &self.approved_changes {
            if id.trim().is_empty() {
                return Err("approved change IDs must be nonblank.".into());
            }
            change
                .validate()
                .map_err(|message| format!("approved change {id:?}: {message}"))?;
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    action: Action,
    target: String,
    capability: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Grant,
    Revoke,
}

impl Change {
    pub(super) fn validate(&self) -> Result<(), &'static str> {
        if !valid_grant_name(&self.target) || !valid_grant_name(&self.capability) {
            return Err("A policy change requires a valid target and capability.");
        }
        Ok(())
    }

    pub(super) fn effect<'a>(
        &self,
        grants: &Grants,
        abilities: impl Iterator<Item = &'a AbilityDecl>,
    ) -> Json {
        let before = has_grant(grants, &self.target, &self.capability);
        let after = matches!(self.action, Action::Grant);
        let mut affected_abilities = Vec::new();
        if before != after {
            affected_abilities.extend(abilities.filter_map(|ability| {
                (ability.target == self.target && ability.capability == self.capability)
                    .then_some(ability.name.lexeme())
            }));
            affected_abilities.sort_unstable();
        }
        json!({
            "change": self,
            "before": before,
            "after": after,
            "affectedAbilities": affected_abilities,
        })
    }

    pub(super) fn apply(self, grants: &mut Grants) {
        match self.action {
            Action::Grant => {
                grants
                    .entry(self.target)
                    .or_default()
                    .insert(self.capability);
            }
            Action::Revoke => {
                if let Some(capabilities) = grants.get_mut(&self.target) {
                    capabilities.remove(&self.capability);
                    if capabilities.is_empty() {
                        grants.remove(&self.target);
                    }
                }
            }
        }
    }
}

pub(super) fn has_grant(grants: &Grants, target: &str, capability: &str) -> bool {
    grants
        .get(target)
        .is_some_and(|capabilities| capabilities.contains(capability))
}

pub(super) fn ability_denial(grants: &Grants, ability: &AbilityDecl) -> Option<String> {
    (!has_grant(grants, &ability.target, &ability.capability)).then(|| {
        format!(
            "Ability '{}' requires grant {:?} for target {:?}.",
            ability.name.lexeme(),
            ability.capability,
            ability.target
        )
    })
}
