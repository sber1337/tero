use std::collections::{BTreeMap, BTreeSet};
use tero_protocol::Frame;
#[derive(Default)]
pub struct Room {
    pub owner: String,
    pub control: String,
    pub online: BTreeSet<String>,
    pub invites: BTreeMap<String, (String, i64)>,
}
impl Room {
    pub fn new(owner: String) -> Self {
        Self {
            owner: owner.clone(),
            control: owner.clone(),
            online: [owner].into(),
            ..Default::default()
        }
    }
    pub fn allowed(&self, member: &str, now: i64) -> bool {
        self.owner == member
            || self
                .invites
                .get(member)
                .is_some_and(|(_, expiry)| *expiry > now)
    }
    pub fn write(&self, member: &str, now: i64) -> bool {
        self.allowed(member, now)
            && self.online.contains(member)
            && (self.control == member
                || self
                    .invites
                    .get(member)
                    .is_some_and(|(m, _)| m == "collaborative")
                    && self.control == self.owner)
    }
    pub fn invite(
        &mut self,
        by: &str,
        member: String,
        mode: String,
        seconds: u32,
        now: i64,
    ) -> bool {
        if by != self.owner
            || member == self.owner
            || !matches!(mode.as_str(), "view" | "control" | "collaborative")
            || !(1..=86400).contains(&seconds)
            || self.invites.len() >= 64 && !self.invites.contains_key(&member)
        {
            return false;
        }
        if mode == "control" {
            self.control = member.clone()
        } else if self.control == member || mode == "collaborative" {
            self.control = self.owner.clone()
        }
        self.invites.insert(member, (mode, now + seconds as i64));
        true
    }
    pub fn remove(&mut self, member: &str) {
        self.online.remove(member);
        self.invites.remove(member);
        if self.control == member {
            self.control = self.owner.clone()
        }
    }
    pub fn members(&self) -> Frame {
        Frame::Members {
            owner: self.owner.clone(),
            control: self.control.clone(),
            online: self.online.iter().cloned().collect(),
        }
    }
}
#[test]
fn transfer() {
    let mut r = Room::new("a".into());
    r.online.insert("b".into());
    assert!(!r.invite("b", "b".into(), "control".into(), 60, 0));
    for m in ["view", "control", "collaborative"] {
        assert!(r.invite("a", "b".into(), m.into(), 60, 0));
        assert_eq!(r.write("b", 1), m != "view");
        assert_eq!(r.write("a", 1), m != "control");
        assert!(!r.write("b", 60))
    }
    r.remove("b");
    assert!(r.write("a", 61));
}
