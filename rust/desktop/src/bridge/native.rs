//! Plan entry inside the native Library. UIKit and macOS keep their standard
//! text surfaces and open the same plan when returning to the Library.
use super::*;

fn today() -> u16 {
    let local = platform::local_date();
    ((local - date(1)).num_days() + 1).clamp(1, LAST as i64) as u16
}

impl Desktop {
    pub(crate) fn native_plan(&mut self, ui: &mut egui::Ui, suppress: bool) -> bool {
        if !self.bridge.native_open {
            if ui
                .add_sized(
                    [ui.available_width(), 44.0],
                    egui::Button::new("The Bridge Church  ·  2027 reading plan  →"),
                )
                .clicked()
                && !suppress
            {
                self.plan_day(today());
                self.bridge.native_open = true;
            }
            return false;
        }
        let day = self.bridge.day;
        if day == 0 {
            self.bridge.native_open = false;
            return false;
        }
        let span = week(day);
        let count = span.clone().filter(|&n| self.study.plan().full(n)).count();
        let total = span.clone().count();
        ui.horizontal(|ui| {
            if ui.button("← Library").clicked() && !suppress {
                self.close_plan()
            }
            if ui.button("Today").clicked() && !suppress {
                self.plan_day(today())
            }
        });
        ui.heading("The Bridge Church");
        ui.label("2027 BIBLE READING PLAN");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(*span.start() > 1, egui::Button::new("‹ Week"))
                .clicked()
                && !suppress
            {
                self.plan_day(day.saturating_sub(7).max(1))
            }
            ui.strong(date(day).format("%b %-d").to_string());
            if ui
                .add_enabled(*span.end() < LAST, egui::Button::new("Week ›"))
                .clicked()
                && !suppress
            {
                self.plan_day((day + 7).min(LAST))
            }
        });
        if self.bridge.day != day {
            return true;
        }
        ui.add(
            egui::ProgressBar::new(count as f32 / total as f32).text(if count == total {
                "☀  Week complete · Sunrise stamp".into()
            } else {
                format!("{count} of {total} days")
            }),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let w = (ui.available_width() - 12.) / 7.;
            let first = date(*span.start());
            let sunday = first - chrono::Days::new(first.weekday().num_days_from_sunday().into());
            for offset in 0..7 {
                let slot = sunday + chrono::Days::new(offset);
                if slot.year() != YEAR {
                    ui.add_sized(
                        [w, 46.],
                        egui::Label::new(slot.format("%a\n–").to_string()).selectable(false),
                    );
                    continue;
                }
                let n = slot.ordinal() as u16;
                let label = format!(
                    "{}\n{}",
                    date(n).format("%a"),
                    if self.study.plan().full(n) {
                        "✓".into()
                    } else {
                        date(n).format("%-d").to_string()
                    }
                );
                if ui
                    .add_sized([w, 46.], egui::Button::new(label).selected(day == n))
                    .clicked()
                    && !suppress
                {
                    self.plan_day(n)
                }
            }
        });
        if self.bridge.day != day {
            return true;
        }
        if date(day).weekday() == chrono::Weekday::Sun {
            ui.heading("Selah Sunday");
        }
        for (i, r) in readings(day).iter().enumerate() {
            let mut done = self.study.plan().read(day, i);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut done, "Read").changed() && !suppress {
                    self.plan_mark(day, i, done, false)
                }
                if ui
                    .add_sized([ui.available_width(), 44.], egui::Button::new(&r.label))
                    .clicked()
                    && !suppress
                {
                    self.plan_read(day, i)
                }
            });
            if let Some(text) = r.excerpt(self) {
                ui.label(RichText::new(text).font(serif(18.)));
            }
        }
        if let Some(i) = self.bridge.active {
            if ui
                .button(format!("Finish {}  →", readings(day)[i].label))
                .clicked()
                && !suppress
            {
                self.plan_mark(day, i, true, true)
            }
        } else if self.study.plan().full(day) {
            ui.strong("Day complete");
        }
        ui.separator();
        ui.strong("P.R.A.Y.  ·  Pause, Reflect, Ask, Yield");
        ui.label("What stayed with you as you read?");
        let mut note = self.study.plan().note(day).to_owned();
        if ui
            .add(
                egui::TextEdit::multiline(&mut note)
                    .id_salt(("plan-note", day))
                    .char_limit(10000)
                    .hint_text("Private reflection on this device"),
            )
            .changed()
        {
            self.plan_note(day, note);
        }
        ui.label("Progress and reflections stay on this device.");
        ui.hyperlink_to("Plan and context guide", "https://www.bridge.tv/bible");
        true
    }
}
