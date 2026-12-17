use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Chat,
    ReadOnly,
    Ask,
    Full,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    Deny,
    Review,
    Allow,
}
pub fn decide(mode: Mode, scoped: bool, change: bool, approved: bool) -> Decision {
    use Decision::*;
    if !scoped || mode == Mode::Chat || change && mode == Mode::ReadOnly {
        return Deny;
    }
    if mode == Mode::Ask && !approved {
        Review
    } else {
        Allow
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grant {
    pub role: String,
    pub hosts: Vec<String>,
    pub groups: Vec<String>,
    pub rights: Vec<String>,
    pub expires: i64,
    pub devices: u16,
}
impl Grant {
    pub fn active_at(&self, at: i64) -> bool {
        self.expires == 0 || self.expires > at
    }

    pub fn admin(&self) -> bool {
        matches!(self.role.as_str(), "Owner" | "Admin")
    }

    pub fn active_admin(&self, at: i64) -> bool {
        self.admin() && self.active_at(at)
    }

    pub fn permits_agent(&self, host: &str, group: &str, operation: &str) -> bool {
        let right = match operation {
            "metrics" => "monitor",
            "logs" => "logs",
            "exec" => "ssh",
            _ => return false,
        };
        self.permits(host, group, "ai") && self.permits(host, group, right)
    }

    pub fn permits(&self, host: &str, group: &str, right: &str) -> bool {
        if self.admin() {
            return true;
        }
        if !self.hosts.iter().any(|h| h == host || h == "*")
            && (group.is_empty() || !self.groups.iter().any(|g| g == group))
        {
            return false;
        }
        match self.role.as_str() {
            "Operator" => matches!(
                right,
                "ssh" | "logs" | "view" | "share" | "control" | "run" | "monitor"
            ),
            "Viewer" => matches!(right, "logs" | "view" | "monitor"),
            "Custom" => self.rights.iter().any(|s| s == right),
            _ => false,
        }
    }
}
#[test]
fn scope_precedes_approval() {
    assert_eq!(decide(Mode::Full, false, true, true), Decision::Deny);
    assert_eq!(decide(Mode::ReadOnly, true, true, true), Decision::Deny);
    assert_eq!(decide(Mode::Ask, true, true, false), Decision::Review);
    let g = Grant {
        role: "Viewer".into(),
        hosts: vec!["x".into()],
        ..Default::default()
    };
    assert!(g.permits("x", "", "view"));
    assert!(!g.permits("x", "", "control"));
    assert!(!g.permits("y", "", "view"));
}

#[test]
fn agent_needs_both_permissions_on_the_same_host() {
    for (operation, right) in [("metrics", "monitor"), ("logs", "logs"), ("exec", "ssh")] {
        let mut grant = Grant {
            role: "Custom".into(),
            hosts: vec!["single".into()],
            groups: vec!["team".into()],
            ..Default::default()
        };
        for flag in ["ai", right] {
            grant.rights = vec![flag.into()];
            assert!(!grant.permits_agent("single", "", operation));
        }
        grant.rights = vec!["ai".into(), right.into()];
        assert!(grant.permits_agent("single", "", operation));
        assert!(grant.permits_agent("other", "team", operation));
        assert!(!grant.permits_agent("other", "private", operation));
        assert!(!grant.permits_agent("single", "", "unsupported"));
    }
}

#[test]
fn grants_expire_at_the_deadline_even_for_admins() {
    let mut grant = Grant {
        role: "Admin".into(),
        ..Default::default()
    };
    assert!(grant.active_admin(500));
    grant.expires = 500;
    assert!(grant.active_admin(499));
    assert!(!grant.active_admin(500));
    assert!(!grant.active_admin(501));
    grant.role = "Viewer".into();
    assert!(grant.active_at(499));
    assert!(!grant.active_admin(499));
}
