use super::*;
use tero_core::Arrangement;

pub(super) use tero_core::{Direction, MAX_PANES, Step, validate_steps as validate};

#[derive(Clone, Debug)]
enum Node {
    Leaf(String),
    Split {
        stacked: bool,
        ratio: f32,
        a: Box<Node>,
        b: Box<Node>,
    },
}

impl Node {
    fn join(stacked: bool, ratio: f32, a: Self, b: Self) -> Self {
        Self::Split {
            stacked,
            ratio,
            a: Box::new(a),
            b: Box::new(b),
        }
    }
    fn build(ids: &[String], steps: &[Step]) -> Self {
        let mut node = Self::Leaf(ids[0].clone());
        for (i, s) in steps.iter().take(ids.len() - 1).enumerate() {
            node.insert(
                &ids[s.pane - 1],
                s.split == Direction::Horizontal,
                s.ratio,
                &ids[i + 1],
            );
        }
        node
    }
    // A branch keeps the original pane on the left/top. The right/bottom
    // child receives the next creation index, including on nested splits.
    fn serialize(&self, pane: usize, out: &mut Vec<Step>) {
        if let Self::Split {
            a,
            b,
            stacked,
            ratio,
        } = self
        {
            out.push(Step {
                pane,
                split: if *stacked {
                    Direction::Horizontal
                } else {
                    Direction::Vertical
                },
                ratio: *ratio,
            });
            let next = out.len() + 1;
            a.serialize(pane, out);
            b.serialize(next, out);
        }
    }
    fn adjust(&mut self, id: &str, action: &str) -> bool {
        let Self::Split {
            a,
            b,
            stacked,
            ratio,
        } = self
        else {
            return false;
        };
        if action == "balance" {
            *ratio = 0.5;
            a.adjust(id, action);
            b.adjust(id, action);
            return true;
        }
        let child = if a.contains(id) { a } else { b };
        if child.adjust(id, action) {
            return true;
        }
        if action == "rotate" {
            *stacked = !*stacked;
            return true;
        }
        if matches!(action, "up" | "down") != *stacked {
            return false;
        }
        let delta = if matches!(action, "left" | "up") {
            -0.05
        } else {
            0.05
        };
        *ratio = (*ratio + delta).clamp(0.1, 0.9);
        true
    }
    fn contains(&self, id: &str) -> bool {
        match self {
            Self::Leaf(k) => k == id,
            Self::Split { a, b, .. } => a.contains(id) || b.contains(id),
        }
    }
    fn list(&self, out: &mut Vec<String>) {
        match self {
            Self::Leaf(k) => out.push(k.clone()),
            Self::Split { a, b, .. } => {
                a.list(out);
                b.list(out);
            }
        }
    }
    fn leaves(&self) -> Vec<String> {
        let mut v = vec![];
        self.list(&mut v);
        v
    }
    fn insert(&mut self, id: &str, stacked: bool, ratio: f32, new: &str) {
        match self {
            Self::Leaf(k) if k == id => {
                *self = Self::join(stacked, ratio, self.clone(), Self::Leaf(new.into()))
            }
            Self::Leaf(_) => (),
            Self::Split { a, b, .. } => {
                if a.contains(id) {
                    a.insert(id, stacked, ratio, new)
                } else {
                    b.insert(id, stacked, ratio, new)
                }
            }
        }
    }
    fn replace(&mut self, id: &str, new: &str, swap: bool) {
        match self {
            Self::Leaf(k) if k == id => *k = new.into(),
            Self::Leaf(k) if swap && k == new => *k = id.into(),
            Self::Leaf(_) => (),
            Self::Split { a, b, .. } => {
                a.replace(id, new, swap);
                b.replace(id, new, swap);
            }
        }
    }
    fn remove(self, id: &str) -> Option<Self> {
        match self {
            Self::Leaf(k) => (k != id).then_some(Self::Leaf(k)),
            Self::Split {
                a,
                b,
                stacked,
                ratio,
            } => match (a.remove(id), b.remove(id)) {
                (Some(a), Some(b)) => Some(Self::join(stacked, ratio, a, b)),
                (a, b) => a.or(b),
            },
        }
    }
    fn arrange(ids: &[String], layout: Arrangement, ratio: f32) -> Self {
        if ids.len() == 1 {
            return Self::Leaf(ids[0].clone());
        }
        let n = ids.len();
        if layout == Arrangement::Grid {
            fn grid(ids: &[String], cols: usize) -> Node {
                if cols == 1 {
                    return Node::arrange(ids, Arrangement::Rows, 0.5);
                }
                let cut = ids.len().div_ceil(cols);
                Node::join(
                    false,
                    1. / cols as f32,
                    Node::arrange(&ids[..cut], Arrangement::Rows, 0.5),
                    grid(&ids[cut..], cols - 1),
                )
            }
            return grid(ids, if n > 4 { 3 } else { 2 });
        }
        let (stacked, cut, share, next) = if layout == Arrangement::Master {
            (false, 1, ratio, Arrangement::Rows)
        } else {
            (
                layout == Arrangement::Rows,
                n / 2,
                (n / 2) as f32 / n as f32,
                layout,
            )
        };
        Self::join(
            stacked,
            share,
            Self::arrange(&ids[..cut], next, ratio),
            Self::arrange(&ids[cut..], next, ratio),
        )
    }
    fn ratio_at(&mut self, index: &mut i32, ratio: f32) -> bool {
        if let Self::Split { ratio: r, a, b, .. } = self {
            if *index == 0 {
                *r = ratio.clamp(0.1, 0.9);
                return true;
            }
            *index -= 1;
            return a.ratio_at(index, ratio) || b.ratio_at(index, ratio);
        }
        false
    }
    // Reserve room for all descendants before clamping a dragged divider.
    fn minimum(&self, gap: i32) -> (i32, i32) {
        match self {
            Self::Leaf(_) => (164, 110),
            Self::Split { a, b, stacked, .. } => {
                let ((x, y), (w, h)) = (a.minimum(gap), b.minimum(gap));
                if *stacked {
                    (x.max(w), y + h + gap)
                } else {
                    (x + w + gap, y.max(h))
                }
            }
        }
    }
    fn draw(&self, rect: Rect, gap: i32, out: &mut Plan) {
        let Self::Split {
            stacked,
            ratio,
            a,
            b,
        } = self
        else {
            if let Self::Leaf(k) = self {
                out.slots.push((k.clone(), rect))
            }
            return;
        };
        let (aw, ah) = a.minimum(gap);
        let (bw, bh) = b.minimum(gap);
        let (min1, min2, total) = if *stacked {
            (ah, bh, rect.h - gap)
        } else {
            (aw, bw, rect.w - gap)
        };
        let cut = if total >= min1 + min2 {
            ((total as f32 * ratio).round() as i32).clamp(min1, total - min2)
        } else {
            (total * min1 / (min1 + min2)).max(1)
        };
        let mut left = rect;
        let mut right = rect;
        if *stacked {
            left.h = cut;
            right.y += cut + gap;
            right.h = total - cut;
        } else {
            left.w = cut;
            right.x += cut + gap;
            right.w = total - cut;
        }
        out.bars.push(Divider {
            stacked: *stacked,
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            cut,
            gap,
        });
        a.draw(left, gap, out);
        b.draw(right, gap, out);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
#[derive(Default)]
pub struct Plan {
    pub slots: Vec<(String, Rect)>,
    pub bars: Vec<Divider>,
}
#[derive(Default)]
pub struct Tiling {
    groups: Vec<Node>,
    pub maximized: bool,
    pub stacked: bool,
}
impl Tiling {
    fn group(&self, id: &str) -> Option<&Node> {
        self.groups.iter().find(|g| g.contains(id))
    }
    pub fn attach_group(&mut self, ids: &[String], steps: &[Step]) {
        if ids.len() > 1 {
            self.groups
                .push(Node::arrange(ids, Arrangement::Columns, 0.5));
            self.restore(&ids[0], steps, Arrangement::Manual, 0.5);
        }
    }
    pub fn group_template(ids: &[String], layout: Arrangement, ratio: f32) -> Vec<Step> {
        let mut steps = Vec::new();
        if ids.len() > 1 {
            Node::arrange(ids, layout, ratio).serialize(1, &mut steps);
        }
        steps
    }
    pub fn snapshot(&self, id: &str) -> Vec<Step> {
        let mut out = vec![];
        if let Some(g) = self.group(id) {
            g.serialize(1, &mut out)
        }
        out
    }
    pub fn restore(&mut self, id: &str, steps: &[Step], mode: Arrangement, ratio: f32) {
        let Some(g) = self.groups.iter_mut().find(|g| g.contains(id)) else {
            return;
        };
        let ids = g.leaves();
        if !steps.is_empty() && ids.len() == steps.len() + 1 {
            // The currently visible order is stable across repeated reloads.
            let labels = (0..ids.len()).map(|n| n.to_string()).collect::<Vec<_>>();
            let order = Node::build(&labels, steps).leaves();
            let mut sorted = ids.clone();
            for (s, k) in order.into_iter().zip(ids) {
                sorted[s.parse::<usize>().unwrap()] = k;
            }
            *g = Node::build(&sorted, steps);
        } else if mode != Arrangement::Manual {
            *g = Node::arrange(&ids, mode, ratio);
        }
        self.maximized = false;
    }
    pub fn diagram(steps: &[Step], mode: Arrangement, ratio: f32, count: usize, gap: i32) -> Plan {
        let ids = (1..=count).map(|i| i.to_string()).collect::<Vec<_>>();
        let mut result = Plan::default();
        let tree = if !steps.is_empty() {
            Node::build(&ids, steps)
        } else {
            Node::arrange(&ids, mode, ratio)
        };
        tree.draw(
            Rect {
                x: 0,
                y: 0,
                w: 1200,
                h: 720,
            },
            gap,
            &mut result,
        );
        result
    }
    pub fn siblings(&self, id: &str) -> Vec<String> {
        self.group(id)
            .map(Node::leaves)
            .unwrap_or_else(|| vec![id.into()])
    }
    pub fn together(&self, id: &str, k: &str) -> bool {
        id == k || self.group(id).is_some_and(|g| g.contains(k))
    }
    pub fn detach(&mut self, id: &str) {
        if let Some(i) = self.groups.iter().position(|g| g.contains(id))
            && let Some(group @ Node::Split { .. }) = self.groups.swap_remove(i).remove(id)
        {
            self.groups.push(group)
        }
    }
    pub fn replace(&mut self, id: &str, new: &str, swap: bool) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.contains(id)) {
            g.replace(id, new, swap)
        }
    }
    pub fn add(&mut self, id: &str, new: &str, ratio: f32, layout: Arrangement) {
        self.detach(new);
        let mut g = if let Some(i) = self.groups.iter().position(|g| g.contains(id)) {
            self.groups.swap_remove(i)
        } else {
            Node::Leaf(id.into())
        };
        g.insert(id, self.stacked, ratio, new);
        if layout != Arrangement::Manual {
            g = Node::arrange(&g.leaves(), layout, ratio);
        }
        self.groups.push(g);
        self.maximized = false;
    }
    pub fn arrange(&mut self, id: &str, mode: Arrangement, ratio: f32) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.contains(id))
            && mode != Arrangement::Manual
        {
            *g = Node::arrange(&g.leaves(), mode, ratio)
        }
        self.maximized = false;
    }
    pub fn drag(&mut self, id: &str, mut index: i32, ratio: f32) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.contains(id))
            && ratio.is_finite()
        {
            g.ratio_at(&mut index, ratio);
        }
    }
    pub fn plan(&self, id: &str, w: i32, h: i32, gap: i32) -> Plan {
        let mut out = Plan::default();
        let rect = Rect {
            x: 0,
            y: 0,
            w: w.max(160),
            h: h.max(110),
        };
        if !self.maximized
            && let Some(g) = self.group(id)
        {
            g.draw(rect, gap, &mut out)
        } else {
            out.slots.push((id.into(), rect))
        }
        out
    }
}
impl Plan {
    fn adjacent(&self, id: &str, direction: &str) -> Option<&str> {
        let (_, a) = self.slots.iter().find(|(k, _)| k == id)?;
        let score = |r: Rect| {
            let dx = 2 * (r.x - a.x) + r.w - a.w;
            let dy = 2 * (r.y - a.y) + r.h - a.h;
            let (forward, cross, span) = match direction {
                "left" => (-dx, dy.abs(), r.h + a.h),
                "right" => (dx, dy.abs(), r.h + a.h),
                "up" => (-dy, dx.abs(), r.w + a.w),
                _ => (dy, dx.abs(), r.w + a.w),
            };
            (forward > 0 && cross < span).then_some((forward, cross))
        };
        self.slots
            .iter()
            .filter_map(|(k, r)| score(*r).map(|s| (s, k.as_str())))
            .min()
            .map(|(_, k)| k)
    }
}
impl State {
    pub fn tile_action(&mut self, ui: &App, op: &str, value: &str) -> Result<()> {
        let id = ui.get_focused().to_string();
        let ru = self.c.prefs.ru;
        let ids = self.tiling.siblings(&id);
        let ratio = self.style.ratio();
        let limit = || {
            if ru {
                "В одной раскладке до восьми панелей"
            } else {
                "A layout can have up to eight panes"
            }
        };
        let mut focus = id.clone();
        match op {
            "tile-layout" => {
                let layout = match value {
                    "grid" => Arrangement::Grid,
                    "rows" => Arrangement::Rows,
                    "columns" => Arrangement::Columns,
                    "master" => Arrangement::Master,
                    _ => Arrangement::Manual,
                };
                let old = self.c.prefs.layout;
                self.c.prefs.layout = layout;
                if let Err(e) = self.save(ui) {
                    self.c.prefs.layout = old;
                    return Err(e);
                }
                self.style.override_layout(layout);
                self.tiling.arrange(&id, layout, ratio);
                ui.global::<Studio>().set_layout(layout as i32);
            }
            "tile-gap" => {
                let gap = value.parse::<u32>()?.clamp(2, 24);
                let old = self.c.prefs.gap;
                self.c.prefs.gap = gap;
                if let Some(db) = &self.db
                    && let Err(e) = db.save(&self.c)
                {
                    self.c.prefs.gap = old;
                    return Err(e);
                }
                self.style.override_gap(gap);
                self.render(ui);
            }
            "split-x" | "split-y" | "split-default" | "tile-join" => {
                ensure!(ids.len() < MAX_PANES, "{}", limit());
                let host = self.tab(&id)?.host.clone();
                self.tiling.stacked =
                    op == "split-y" || (op == "split-default" && self.style.stacked());
                if op == "tile-join" {
                    self.tab(value)?;
                    ensure!(!self.tiling.together(&id, value), "SSH");
                    self.tiling
                        .add(&id, value, ratio, self.style.layout(&self.c.prefs));
                    self.dismiss(ui);
                    self.show_tab(ui, value, false);
                } else {
                    if op != "split-default" {
                        self.style.override_layout(Arrangement::Manual);
                    }
                    self.connect(ui, &host, true)?;
                }
                return Ok(());
            }
            "tile-restore" => {
                let count = self.style.pane_count();
                ensure!(
                    count >= ids.len() && count <= MAX_PANES,
                    "{}",
                    if ru {
                        "Сначала отделите лишние панели"
                    } else {
                        "Detach extra panes first"
                    }
                );
                let tab = self.tab(&id)?;
                ensure!(
                    tab.link.is_some(),
                    "{}",
                    if ru {
                        "Сначала подключитесь к серверу"
                    } else {
                        "Connect to the server first"
                    }
                );
                let host = tab.host.clone();
                let bash = tab.bash;
                self.dismiss(ui);
                for _ in ids.len()..count {
                    self.focus_tile(ui, &id);
                    self.open_terminal(ui, &host, true, bash, true)?;
                }
                self.tiling.restore(
                    &id,
                    self.style.steps(),
                    self.style.template_layout(&self.c.prefs),
                    ratio,
                );
                self.focus_tile(ui, &id);
                self.changes = true;
                return Ok(());
            }
            "tile-rotate" | "tile-balance" | "tile-size" => {
                if let Some(g) = self.tiling.groups.iter_mut().find(|g| g.contains(&id)) {
                    g.adjust(
                        &id,
                        match op {
                            "tile-rotate" => "rotate",
                            "tile-balance" => "balance",
                            _ => value,
                        },
                    );
                }
                self.tiling.maximized = false;
                self.dismiss(ui);
                self.focus_tile(ui, &id);
            }
            "tile-max" => {
                if ids.len() > 1 {
                    self.tiling.maximized = !self.tiling.maximized;
                }
            }
            "tile-detach" => {
                self.tiling.detach(&id);
                self.tiling.maximized = false;
            }
            "tile-focus" | "tile-swap" => {
                let pos = ids.iter().position(|v| v == &id).unwrap_or_default();
                let plan = self.tiling.plan(
                    &id,
                    ui.get_surface_w(),
                    ui.get_surface_h(),
                    self.style.gap(&self.c.prefs) as i32,
                );
                let next = if value.is_empty() {
                    ids[(pos + 1) % ids.len()].as_str()
                } else if let Some(k) = plan.adjacent(&id, value) {
                    k
                } else {
                    return Ok(());
                };
                if op == "tile-swap" {
                    self.tiling.replace(&id, next, true)
                } else {
                    focus = next.to_string()
                }
            }
            _ => bail!("layout"),
        }
        if matches!(op, "tile-focus" | "tile-swap" | "tile-detach" | "tile-max") {
            self.dismiss(ui);
            self.focus_tile(ui, &focus)
        }
        self.changes = true;
        Ok(())
    }
    pub fn focus_tile(&mut self, ui: &App, id: &str) {
        ui.set_focus_phase(
            self.tabs
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.phase.clone())
                .unwrap_or_default(),
        );
        ui.set_tab(id.into());
        ui.set_focused(id.into());
        ui.invoke_take_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn template_round_trip_with_two_split_children() {
        let mut t = Tiling::default();
        t.add("a", "b", 0.6, Arrangement::Manual);
        t.stacked = true;
        t.add("a", "c", 0.2, Arrangement::Manual);
        t.add("b", "d", 0.7, Arrangement::Manual);
        let before = t.plan("a", 1200, 800, 6).slots;
        let steps = t.snapshot("b");
        validate(&steps).unwrap();
        t.arrange("a", Arrangement::Columns, 0.5);
        for _ in 0..2 {
            t.restore("a", &steps, Arrangement::Manual, 0.5);
            assert_eq!(t.plan("a", 1200, 800, 6).slots, before);
        }
        let tree = &mut t.groups[0];
        tree.adjust("b", "rotate");
        tree.adjust("c", "up");
        assert_ne!(steps, t.snapshot("a"));
    }
    #[test]
    fn nested_tiles_resize_and_collapse() {
        let mut t = Tiling::default();
        t.add("a", "b", 0.5, Arrangement::Manual);
        t.stacked = true;
        t.add("b", "c", 0.5, Arrangement::Manual);
        t.drag("b", 1, 0.3);
        let p = t.plan("a", 1206, 606, 6);
        assert_eq!(
            p.slots[2].1,
            Rect {
                x: 606,
                y: 186,
                w: 600,
                h: 420
            }
        );
        assert_eq!(p.bars.len(), 2);
        assert_eq!(p.adjacent("b", "down"), Some("c"));
        assert_eq!(p.adjacent("c", "left"), Some("a"));
        assert_eq!(p.adjacent("a", "left"), None);
        t.replace("b", "a", true);
        assert_eq!(t.siblings("b"), ["b", "a", "c"]);
        t.detach("a");
        assert_eq!(t.siblings("b"), ["b", "c"]);
        t.detach("b");
        assert!(t.groups.is_empty())
    }
    #[test]
    fn presets_keep_all_tiles_in_bounds() {
        for mode in [
            Arrangement::Master,
            Arrangement::Grid,
            Arrangement::Columns,
            Arrangement::Rows,
        ] {
            let mut t = Tiling::default();
            for i in 1..MAX_PANES {
                t.add("0", &i.to_string(), 0.55, mode);
                let p = t.plan("0", 790, 488, 12);
                assert_eq!(p.slots.len(), i + 1);
                for (j, (_, a)) in p.slots.iter().enumerate() {
                    assert!(
                        a.x >= 0
                            && a.y >= 0
                            && a.w > 0
                            && a.h > 0
                            && a.x + a.w <= 790
                            && a.y + a.h <= 488
                    );
                    for (_, b) in &p.slots[..j] {
                        assert!(
                            a.x >= b.x + b.w
                                || b.x >= a.x + a.w
                                || a.y >= b.y + b.h
                                || b.y >= a.y + a.h
                        )
                    }
                }
            }
        }
    }
}
