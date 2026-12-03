use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Duplicates,
    Extends,
    DependsOn,
    Contradicts,
    DerivedFrom,
    Supersedes,
    Supports,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Symmetric,
    AToB,
    BToA,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
pub enum Label {
    Relation {
        kind: RelationKind,
        direction: Direction,
    },
    NoRelation {},
}

impl Label {
    pub const NO_RELATION: Self = Self::NoRelation {};
}

impl RelationKind {
    pub const ALL: [Self; 7] = [
        Self::Duplicates,
        Self::Extends,
        Self::DependsOn,
        Self::Contradicts,
        Self::DerivedFrom,
        Self::Supersedes,
        Self::Supports,
    ];

    pub fn symmetric(self) -> bool {
        matches!(self, Self::Duplicates | Self::Contradicts)
    }

    pub fn endpoints<'a>(
        self,
        direction: Direction,
        a: &'a str,
        b: &'a str,
    ) -> Result<(&'a str, &'a str), &'static str> {
        if a == b || a.trim().is_empty() || b.trim().is_empty() {
            return Err("distinct nonempty endpoints required");
        }
        match (self.symmetric(), direction) {
            (true, Direction::Symmetric) => Ok(if a < b { (a, b) } else { (b, a) }),
            (false, Direction::AToB) => Ok((a, b)),
            (false, Direction::BToA) => Ok((b, a)),
            _ => Err("direction incompatible with relation kind"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_seven_edge_kinds_with_canonical_symmetric_ends() {
        for kind in RelationKind::ALL {
            if kind.symmetric() {
                assert_eq!(
                    kind.endpoints(Direction::Symmetric, "b", "a"),
                    Ok(("a", "b"))
                );
                assert_eq!(
                    kind.endpoints(Direction::Symmetric, "a", "b"),
                    Ok(("a", "b"))
                );
                assert!(kind.endpoints(Direction::AToB, "a", "b").is_err());
            } else {
                assert_eq!(
                    kind.endpoints(Direction::AToB, "a", "b"),
                    kind.endpoints(Direction::BToA, "b", "a")
                );
                assert_ne!(
                    kind.endpoints(Direction::AToB, "a", "b"),
                    kind.endpoints(Direction::AToB, "b", "a")
                );
                assert!(kind.endpoints(Direction::Symmetric, "a", "b").is_err());
            }
            assert!(kind.endpoints(Direction::Symmetric, "a", "a").is_err());
        }
        for invalid in ["no_relation", "related_to"] {
            assert!(serde_json::from_value::<RelationKind>(serde_json::json!(invalid)).is_err());
        }
        assert_eq!(
            serde_json::from_str::<Label>(r#"{"outcome":"no_relation"}"#).unwrap(),
            Label::NO_RELATION
        );
        assert!(
            serde_json::from_str::<Label>(r#"{"outcome":"no_relation","kind":"supports"}"#)
                .is_err()
        );
    }
}
