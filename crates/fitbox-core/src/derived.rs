//! Safe registry for future custom derived fields.
//!
//! Plugins are intentionally not executable code in this slice. They are
//! declarative entries that the app can list and later turn into safe, tested
//! calculators.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivedFieldKind {
    Native,
    Developer,
    Calculated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedFieldSpec {
    pub id: String,
    pub name: String,
    pub expression: String,
    pub description: String,
    pub kind: DerivedFieldKind,
}

#[derive(Debug, Clone, Default)]
pub struct DerivedFieldRegistry {
    fields: BTreeMap<String, DerivedFieldSpec>,
}

impl DerivedFieldRegistry {
    pub fn builtin() -> DerivedFieldRegistry {
        let mut registry = DerivedFieldRegistry::default();
        registry.register(DerivedFieldSpec {
            id: "power_to_weight".to_string(),
            name: "Power to weight".to_string(),
            expression: "power / weight_kg".to_string(),
            description: "Watts per kilogram when both power and weight are available.".to_string(),
            kind: DerivedFieldKind::Calculated,
        });
        registry.register(DerivedFieldSpec {
            id: "grade_smoothed".to_string(),
            name: "Smoothed grade".to_string(),
            expression: "grade(30m)".to_string(),
            description: "Grade over a 30 metre window to reduce altitude noise.".to_string(),
            kind: DerivedFieldKind::Calculated,
        });
        registry
    }

    pub fn register(&mut self, field: DerivedFieldSpec) -> bool {
        if !valid_expression(&field.expression) {
            return false;
        }
        self.fields.insert(field.id.clone(), field).is_none()
    }

    pub fn get(&self, id: &str) -> Option<&DerivedFieldSpec> {
        self.fields.get(id)
    }

    pub fn list(&self) -> Vec<&DerivedFieldSpec> {
        self.fields.values().collect()
    }
}

pub fn valid_expression(expression: &str) -> bool {
    let trimmed = expression.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 160
        && !trimmed.contains("unsafe")
        && !trimmed.contains("include")
        && !trimmed.contains("load")
        && !trimmed.contains("http")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registry_lists_calculated_fields() {
        let registry = DerivedFieldRegistry::builtin();

        assert_eq!(registry.list().len(), 2);
        assert!(registry.get("power_to_weight").is_some());
        assert!(registry.get("grade_smoothed").is_some());
    }

    #[test]
    fn rejects_unsafe_plugin_expressions() {
        let mut registry = DerivedFieldRegistry::builtin();
        let accepted = registry.register(DerivedFieldSpec {
            id: "custom".to_string(),
            name: "Custom".to_string(),
            expression: "unsafe load(\"file\")".to_string(),
            description: "should be rejected".to_string(),
            kind: DerivedFieldKind::Calculated,
        });

        assert!(!accepted);
        assert!(registry.get("custom").is_none());
    }
}
