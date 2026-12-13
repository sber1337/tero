use super::*;

// Only armed for a single disposable --demo --bench-loopback session.
#[derive(Default)]
pub(super) struct Latency {
    waiting: Option<(String, Instant)>,
    samples: Vec<u128>,
}
impl Latency {
    pub(super) fn observe(&mut self, ui: &App) {
        if !ui.get_left_live() {
            return;
        }
        let runs = ui.get_left_runs();
        if let Some((marker, start)) = &self.waiting {
            if !runs.iter().any(|r| r.value.contains(marker.as_str())) {
                return;
            }
            self.samples.push(start.elapsed().as_micros());
            if self.samples.len() == 40 {
                self.samples.sort_unstable();
                eprintln!(
                    "SSH input to Slint model, 40 echoes: median {} us, p95 {} us",
                    (self.samples[19] + self.samples[20]) / 2,
                    self.samples[37]
                );
                let _ = slint::quit_event_loop();
                return;
            }
        } else if !runs.iter().any(|r| r.value.contains("ready")) {
            return;
        }
        let marker = format!("test{:03}", self.samples.len());
        self.waiting = Some((marker.clone(), Instant::now()));
        ui.global::<Bus>()
            .invoke_input(ui.get_tab(), 0, format!("{marker}\r").into());
    }
}
