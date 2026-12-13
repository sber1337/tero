#[derive(Debug, PartialEq, Eq)]
pub(super) enum Placement {
    Focus,
    Single,
    First,
    Second,
}

pub(super) fn placement(
    first: &str,
    second: &str,
    focused: &str,
    target: &str,
    alongside: bool,
) -> Placement {
    if target == first || target == second {
        Placement::Focus
    } else if !alongside || first.is_empty() {
        Placement::Single
    } else if second.is_empty() || focused == first {
        Placement::Second
    } else {
        Placement::First
    }
}

#[cfg(test)]
mod tests {
    use super::{Placement::*, placement};

    #[test]
    fn visible_tabs_only_move_focus() {
        for alongside in [true, false] {
            assert_eq!(placement("a", "b", "b", "a", alongside), Focus);
            assert_eq!(placement("a", "b", "a", "b", alongside), Focus);
            assert_eq!(placement("a", "", "a", "a", alongside), Focus);
        }
    }

    #[test]
    fn alongside_keeps_the_focused_session_in_place() {
        assert_eq!(placement("a", "", "a", "b", true), Second);
        assert_eq!(placement("a", "b", "a", "c", true), Second);
        assert_eq!(placement("a", "b", "b", "c", true), First);
    }

    #[test]
    fn ordinary_navigation_or_empty_workspace_opens_one_tab() {
        assert_eq!(placement("a", "b", "b", "c", false), Single);
        assert_eq!(placement("", "", "", "a", true), Single);
    }
}
