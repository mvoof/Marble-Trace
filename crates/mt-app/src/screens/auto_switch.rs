use super::*;
pub use mt_model::sim::car_catalogue::CatalogueCar as SwitchCar;
use mt_model::sim::session::SessionType;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum RuleContext {
    Practice,
    Qualify,
    Race,
    Garage,
}

impl RuleContext {
    pub const ALL: [Self; 4] = [Self::Practice, Self::Qualify, Self::Race, Self::Garage];

    pub fn from_sim(on_track: Option<bool>, session: Option<&SessionType>) -> Option<Self> {
        match (on_track, session) {
            (Some(false), _) => Some(Self::Garage),
            (Some(true), Some(SessionType::Practice)) => Some(Self::Practice),
            (Some(true), Some(SessionType::Qualify)) => Some(Self::Qualify),
            (Some(true), Some(SessionType::Race)) => Some(Self::Race),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Practice => "Practice",
            Self::Qualify => "Qualify",
            Self::Race => "Race",
            Self::Garage => "Garage",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwitchSituation {
    pub context: Option<RuleContext>,
    pub car_id: Option<i32>,
    pub car_class: Option<String>,
}

impl SwitchSituation {
    pub fn new(context: Option<RuleContext>, car_id: Option<i32>, car_class: Option<&str>) -> Self {
        Self {
            context,
            car_id,
            car_class: car_class.map(str::to_owned),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoRule {
    pub id: String,
    pub context: Option<RuleContext>,
    pub car_class: Option<String>,
    pub car_id: Option<i32>,
    pub layout_id: String,
}

impl AutoRule {
    fn same_conditions(&self, other: &Self) -> bool {
        self.context == other.context
            && self.car_class == other.car_class
            && self.car_id == other.car_id
    }

    fn rank(&self, situation: &SwitchSituation) -> Option<u8> {
        let context = situation.context?;
        (self.context.is_none_or(|value| value == context)
            && self
                .car_class
                .as_ref()
                .is_none_or(|value| Some(value) == situation.car_class.as_ref())
            && self
                .car_id
                .is_none_or(|value| Some(value) == situation.car_id))
        .then(|| {
            u8::from(self.context.is_some())
                + if self.car_id.is_some() {
                    4
                } else if self.car_class.is_some() {
                    2
                } else {
                    0
                }
        })
    }
}

fn winner<'rules>(
    rules: impl Iterator<Item = &'rules AutoRule>,
    situation: &SwitchSituation,
) -> Option<&'rules AutoRule> {
    rules
        .filter_map(|rule| Some((rule.rank(situation)?, rule)))
        .max_by(|(left_rank, left), (right_rank, right)| {
            left_rank
                .cmp(right_rank)
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|(_, rule)| rule)
}

pub fn switch_catalogue() -> Vec<SwitchCar> {
    mt_sim_iracing::car_badges::car_catalogue()
}

impl Screens {
    pub fn auto_switch_enabled(&self) -> bool {
        self.data
            .app
            .get("autoSwitchLayouts")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }

    pub fn auto_rules(&self) -> Vec<AutoRule> {
        self.data
            .auto_switch_rules
            .iter()
            .filter_map(|fields| {
                AutoRule::deserialize(serde_json::Value::Object(fields.clone())).ok()
            })
            .filter(|rule| self.layout(&rule.layout_id).is_some())
            .collect()
    }

    pub fn situation(&self) -> Option<&SwitchSituation> {
        self.situation.as_ref()
    }

    pub fn layout_for(&self, situation: &SwitchSituation) -> Option<&str> {
        let rules = self.auto_rules();
        self.layout(&winner(rules.iter(), situation)?.layout_id)
            .map(|layout| layout.id.as_str())
    }

    pub fn observe_situation(&mut self, situation: Option<SwitchSituation>) {
        if self.situation != situation {
            self.situation = situation;
            self.apply_switch();
        }
    }

    pub fn hide_in_garage(&self) -> bool {
        self.hide_in_garage
    }

    pub fn set_auto_switch_enabled(&mut self, enabled: bool) {
        if self.auto_switch_enabled() != enabled {
            self.data
                .app
                .insert("autoSwitchLayouts".into(), enabled.into());
            self.switch_changed = true;
            self.apply_switch();
        }
    }

    pub fn add_rule(&mut self, rule: AutoRule) -> Result<()> {
        self.write_rule(None, rule)
    }

    pub fn update_rule(&mut self, rule: AutoRule) -> Result<()> {
        let index = self.rule_index(&rule.id).ok_or(Error::Missing)?;
        self.write_rule(Some(index), rule)
    }

    fn write_rule(&mut self, index: Option<usize>, rule: AutoRule) -> Result<()> {
        self.layout(&rule.layout_id).ok_or(Error::Missing)?;
        if rule.id.trim().is_empty()
            || rule.car_id.is_some_and(|id| id < 0)
            || rule
                .car_class
                .as_ref()
                .is_some_and(|class| class.trim().is_empty())
            || rule.car_id.is_some() && rule.car_class.is_some()
        {
            return Err(Error::InvalidProfile);
        }
        if self.auto_rules().iter().any(|other| {
            if index.is_some() && rule.id == other.id {
                return false;
            }
            rule.id == other.id || rule.same_conditions(other)
        }) {
            return Err(Error::Duplicate);
        }
        let mut fields = match serde_json::to_value(rule).map_err(|_| Error::InvalidProfile)? {
            serde_json::Value::Object(fields) => fields,
            _ => return Err(Error::InvalidProfile),
        };
        if let Some(index) = index {
            let existing = &mut self.data.auto_switch_rules[index];
            if fields
                .iter()
                .all(|(key, value)| existing.get(key) == Some(value))
            {
                return Ok(());
            }
            existing.append(&mut fields);
        } else {
            self.data.auto_switch_rules.push(fields);
        }
        self.switch_changed = true;
        self.apply_switch();
        Ok(())
    }

    fn rule_index(&self, id: &str) -> Option<usize> {
        self.data
            .auto_switch_rules
            .iter()
            .position(|fields| fields.get("id").and_then(serde_json::Value::as_str) == Some(id))
    }

    pub fn remove_rule(&mut self, id: &str) -> Result<()> {
        let index = self.rule_index(id).ok_or(Error::Missing)?;
        self.data.auto_switch_rules.remove(index);
        self.switch_changed = true;
        self.apply_switch();
        Ok(())
    }

    pub(super) fn remove_layout_rules(&mut self, id: &str) {
        let before = self.data.auto_switch_rules.len();
        self.data
            .auto_switch_rules
            .retain(|rule| rule.get("layoutId").and_then(serde_json::Value::as_str) != Some(id));
        if before != self.data.auto_switch_rules.len() {
            self.switch_changed = true;
            self.apply_switch();
        }
    }

    pub fn rule_redundant(&self, id: &str, catalogue: &[SwitchCar]) -> Option<Vec<String>> {
        let rules = self.auto_rules();
        let rule = rules.iter().find(|rule| rule.id == id)?;
        let mut cars: Vec<_> = catalogue
            .iter()
            .map(|car| (Some(car.car_id), Some(car.badge.as_str())))
            .collect();
        if let Some(car) = rule.car_id {
            if !cars.iter().any(|(known, _)| *known == Some(car)) {
                return None;
            }
        } else {
            cars.extend(
                rules
                    .iter()
                    .filter_map(|rule| rule.car_class.as_deref().map(|class| (None, Some(class)))),
            );
            cars.push((None, None));
        }
        let mut taking_over = std::collections::BTreeSet::new();
        for context in RuleContext::ALL {
            for &(car, class) in &cars {
                let situation = SwitchSituation::new(Some(context), car, class);
                if winner(rules.iter(), &situation) == Some(rule) {
                    let replacement =
                        winner(rules.iter().filter(|other| other.id != id), &situation)?;
                    if replacement.layout_id != rule.layout_id {
                        return None;
                    }
                    taking_over.insert(replacement.id.clone());
                }
            }
        }
        Some(taking_over.into_iter().collect())
    }

    fn apply_switch(&mut self) {
        let target = self
            .auto_switch_enabled()
            .then(|| {
                self.situation()
                    .and_then(|situation| self.layout_for(situation))
            })
            .flatten()
            .map(str::to_owned);
        self.hide_in_garage = self.auto_switch_enabled()
            && self
                .situation()
                .is_some_and(|situation| situation.context == Some(RuleContext::Garage))
            && target.is_none();
        if let Some(id) = target {
            let _ = self.activate(&id);
        }
    }
}
