//! The Bridge Church's 2027 plan. Days are one-based calendar ordinals.
//! Completion is explicit. Only the focused Passage can advance a bookmark.
use super::*;
use chrono::{Datelike, NaiveDate};
use std::{collections::BTreeMap, sync::LazyLock};
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod schedule;

const YEAR: i32 = 2027;
const LAST: u16 = schedule::DAYS.len() as u16;

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Progress {
    completed: BTreeMap<u16, u8>,
    notes: BTreeMap<u16, String>,
    bookmarks: BTreeMap<(u16, usize), String>,
}

#[derive(Default)]
pub(super) struct Session {
    day: u16,
    active: Option<usize>,
    pending: Option<(String, usize)>,
    reward: bool,
    dirty: bool,
    #[cfg(not(target_arch = "wasm32"))]
    native_open: bool,
}

#[derive(Debug)]
struct Reading {
    label: String,
    book: &'static str,
    chapters: (u32, u32),
    verses: Option<(u32, u32)>,
}

impl Reading {
    fn parse(label: &'static str) -> Self {
        fn range(s: &str) -> (u32, u32) {
            let (a, b) = s.split_once('–').unwrap_or((s, s));
            (a.parse().unwrap(), b.parse().unwrap())
        }
        let (book, numbers) = label.rsplit_once(' ').unwrap();
        let (chapters, verses) = numbers
            .split_once(':')
            .map_or((numbers, None), |(c, v)| (c, Some(range(v))));
        Self {
            label: label.replace("Psalms ", "Psalm "),
            book,
            chapters: range(chapters),
            verses,
        }
    }

    fn contains(&self, p: &Passage) -> bool {
        p.book_id == self.book
            && (self.chapters.0..=self.chapters.1).contains(&p.chapter)
            && self
                .verses
                .is_none_or(|(a, b)| p.verse_start <= b && p.verse_end >= a)
    }

    fn target(&self, library: &Library) -> Option<String> {
        library
            .chapter(&format!("{}:{}", self.book, self.chapters.0))?
            .1
            .passage_ids
            .iter()
            .find(|id| library.passage(id).is_some_and(|p| self.contains(p)))
            .cloned()
    }

    fn excerpt(&self, app: &Desktop) -> Option<String> {
        let (a, b) = self.verses?;
        let chapter = library_chapter(&app.library, self.book, self.chapters.0)?;
        let words = chapter
            .passage_ids
            .iter()
            .filter_map(|id| app.library.passage(id))
            .flat_map(|p| {
                &app.reading_text
                    .passage(p, app.state.scripture_translation)
                    .verses
            })
            .filter(|v| (a..=b).contains(&v.number))
            .map(|v| v.text.as_str())
            .collect::<Vec<_>>();
        (!words.is_empty()).then(|| words.join(" "))
    }
}
fn library_chapter<'a>(
    library: &'a Library,
    book: &str,
    n: u32,
) -> Option<&'a cross_canon_core::Chapter> {
    library.chapter(&format!("{book}:{n}")).map(|(_, c)| c)
}
fn readings(day: u16) -> &'static [Reading] {
    static PLAN: LazyLock<Vec<Vec<Reading>>> = LazyLock::new(|| {
        schedule::DAYS
            .iter()
            .map(|line| line.split(';').map(Reading::parse).collect())
            .collect()
    });
    PLAN.get(day.wrapping_sub(1) as usize)
        .map_or(&[], Vec::as_slice)
}
fn date(day: u16) -> NaiveDate {
    NaiveDate::from_yo_opt(YEAR, day.into()).unwrap()
}
fn week(day: u16) -> std::ops::RangeInclusive<u16> {
    let offset = date(day).weekday().num_days_from_sunday() as u16;
    day.saturating_sub(offset).max(1)..=(day + 6 - offset).min(LAST)
}
impl Progress {
    fn read(&self, day: u16, i: usize) -> bool {
        self.completed.get(&day).copied().unwrap_or_default() & (1 << i) != 0
    }
    fn next(&self, day: u16) -> Option<usize> {
        (0..readings(day).len()).find(|&i| !self.read(day, i))
    }
    fn full(&self, day: u16) -> bool {
        self.next(day).is_none()
    }
    fn mark(&mut self, day: u16, i: usize, read: bool) {
        let flags = self.completed.entry(day).or_default();
        if read {
            *flags |= 1 << i;
            self.bookmarks.remove(&(day, i));
        } else {
            *flags &= !(1 << i);
        }
    }
    fn note(&self, day: u16) -> &str {
        self.notes.get(&day).map_or("", String::as_str)
    }
}

impl Desktop {
    pub(super) fn cancel_plan_load(&mut self) {
        if let Some((_target, _)) = self.bridge.pending.take() {
            #[cfg(target_arch = "wasm32")]
            browser_library::cancel_navigation(Some(&_target));
        }
    }

    pub(super) fn close_plan(&mut self) {
        self.cancel_plan_load();
        self.bridge = Session {
            dirty: true,
            ..Default::default()
        };
    }

    fn plan_day(&mut self, day: u16) {
        self.cancel_plan_load();
        self.bridge.day = day;
        self.bridge.active = None;
        self.bridge.reward = false;
        self.bridge.dirty = true;
    }

    fn plan_read(&mut self, day: u16, i: usize) {
        let Some(r) = readings(day).get(i) else {
            return;
        };
        let target = self
            .study
            .plan()
            .bookmarks
            .get(&(day, i))
            .filter(|id| self.library.passage(id).is_some_and(|p| r.contains(p)))
            .cloned()
            .or_else(|| r.target(&self.library));
        if let Some(id) = target {
            self.plan_day(day);
            self.bridge.pending = Some((id.clone(), i));
            self.open(id);
        }
    }

    pub(super) fn plan_jump(&mut self, id: &str) {
        if let Some((target, i)) = self.bridge.pending.take() {
            if target == id {
                self.bridge.active = Some(i);
                self.bridge.dirty = true;
                return;
            }
        }
        if self.bridge.active.is_some() {
            self.close_plan()
        }
    }

    pub(super) fn plan_bookmark(&mut self, id: &str) {
        let Some(i) = self.bridge.active else { return };
        let day = self.bridge.day;
        let r = &readings(day)[i];
        if r.verses.is_some() || self.study.plan().read(day, i) {
            return;
        }
        if self.library.passage(id).is_some_and(|p| r.contains(p))
            && self
                .study
                .plan()
                .bookmarks
                .get(&(day, i))
                .is_none_or(|v| v != id)
        {
            self.study.edit_plan().bookmarks.insert((day, i), id.into());
        }
    }

    fn plan_mark(&mut self, day: u16, i: usize, read: bool, advance: bool) {
        if readings(day).get(i).is_none() {
            return;
        }
        self.study.edit_plan().mark(day, i, read);
        self.plan_day(day);
        if let Some(next) = self.study.plan().next(day) {
            if advance {
                self.plan_read(day, next)
            }
        } else {
            self.bridge.reward = true
        }
    }

    fn plan_note(&mut self, day: u16, text: String) {
        if text.chars().count() > 10000 || self.study.plan().note(day) == text {
            return;
        }
        let notes = &mut self.study.edit_plan().notes;
        if text.is_empty() {
            notes.remove(&day);
        } else {
            notes.insert(day, text);
        }
    }
}

#[cfg(any(target_arch = "wasm32", test))]
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub(super) enum Action {
    Show { day: u16 },
    Read { day: u16, part: usize },
    Mark { day: u16, part: usize, read: bool },
    Finish { day: u16, part: usize },
    Note { day: u16, body: String },
    Close,
}

#[cfg(any(target_arch = "wasm32", test))]
impl Desktop {
    pub(super) fn plan_action(&mut self, action: Action) {
        use Action::*;
        let selected = self.bridge.day;
        match action {
            Show { day } if (1..=LAST).contains(&day) => self.plan_day(day),
            Close => self.close_plan(),
            _ if selected == 0 => (),
            Read { day, part } if day == selected => self.plan_read(day, part),
            Mark { day, part, read } if day == selected => self.plan_mark(day, part, read, false),
            Finish { day, part } if day == selected && self.bridge.active == Some(part) => {
                self.plan_mark(day, part, true, true)
            }
            Note { day, body } if day == selected => self.plan_note(day, body),
            _ => (),
        }
    }

    pub(super) fn plan_snapshot(&mut self) -> Option<serde_json::Value> {
        if !std::mem::take(&mut self.bridge.dirty) {
            return None;
        }
        let day = self.bridge.day;
        if day == 0 {
            return Some(serde_json::json!({"closed":true}));
        }
        if self.bridge.pending.is_some() {
            return Some(serde_json::json!({"loading":true}));
        }
        let progress = self.study.plan();
        let span = week(day);
        let next_sunday = span.end() + 1;
        let days = span
            .map(|n| {
                serde_json::json!({
                    "day":n,"full":progress.full(n),
                    "parts":readings(n).iter().enumerate().map(|(i,r)|serde_json::json!({
                        "title":r.label,"read":progress.read(n,i),
                        "started":progress.bookmarks.contains_key(&(n,i))
                    })).collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        let active = self.bridge.active.map(|i| &readings(day)[i]);
        Some(serde_json::json!({
            "day":day,"week":days,"active":self.bridge.active,"next":progress.next(day),
            "nextSunday":readings(next_sunday).first().map(|r| serde_json::json!({
                "day":next_sunday,"title":r.label
            })),
            "reward":self.bridge.reward,"note":progress.note(day),
            "excerpt":active.and_then(|r|r.excerpt(self)),
            "end":active.filter(|r|r.verses.is_none()).and_then(|r|library_chapter(&self.library,r.book,r.chapters.1)?.passage_ids.last()),
            "total":progress.completed.keys().filter(|&&n|progress.full(n)).count(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_plan_weeks_run_sunday_through_saturday_within_2027() {
        assert_eq!(week(1), 1..=2);
        assert_eq!(week(3), 3..=9);
        assert_eq!(week(9), 3..=9);
        assert_eq!(week(10), 10..=16);
        assert_eq!(week(365), 360..=365);
        for day in 1..=LAST {
            let span = week(day);
            assert!(span.contains(&day));
            let (first, last) = span.into_inner();
            assert!(first == 1 || date(first).weekday() == chrono::Weekday::Sun);
            assert!(last == LAST || date(last).weekday() == chrono::Weekday::Sat);
            assert!(last - first < 7);
        }
    }

    #[test]
    fn bridge_plan_matches_calendar_and_both_reader_translations() {
        let library = Arc::new(
            Library::load(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap(),
        );
        let mut app = Desktop::initialize(&egui::Context::default(), None, library);
        let mut sundays = 0;
        for day in 1..=LAST {
            let list = readings(day);
            assert!((1..=5).contains(&list.len()));
            if date(day).weekday() == chrono::Weekday::Sun {
                assert_eq!(list.len(), 1);
                assert_eq!(list[0].book, "Philippians");
                assert!(list[0].verses.is_some());
                sundays += 1;
            }
            for r in list {
                assert!(r.target(&app.library).is_some(), "{day} {r:?}");
                assert!(r.chapters.0 <= r.chapters.1);
                for n in r.chapters.0..=r.chapters.1 {
                    assert!(
                        library_chapter(&app.library, r.book, n).is_some(),
                        "{day} {r:?}"
                    );
                }
                if let Some((a, b)) = r.verses {
                    assert!(a <= b);
                    for t in [
                        reading_translation::Translation::Web,
                        reading_translation::Translation::Msb,
                    ] {
                        app.state.scripture_translation = t;
                        assert!(r.excerpt(&app).is_some(), "{day} {r:?} {t:?}");
                    }
                }
            }
        }
        assert_eq!(sundays, 52);
        assert_eq!(readings(176).last().unwrap().label, "Proverbs 1:1–6");
        assert_eq!(readings(365).last().unwrap().label, "Proverbs 31:23–31");

        app.plan_action(Action::Show { day: 9 });
        app.plan_action(Action::Read { day: 9, part: 0 });
        assert_eq!(app.current_passage().chapter_id, "Genesis:23");
        let anchor = app.library.chapter("Genesis:24").unwrap().1.passage_ids[1].clone();
        app.remember_location(anchor.clone());
        app.plan_action(Action::Show { day: 9 });
        app.plan_action(Action::Read { day: 9, part: 0 });
        assert_eq!(app.current_passage().id, anchor);
        app.plan_action(Action::Finish { day: 9, part: 0 });
        assert_eq!(app.current_passage().chapter_id, "Matthew:7");
        app.plan_action(Action::Finish { day: 9, part: 0 });
        assert_eq!(app.plan_snapshot().unwrap()["next"], 1);
        app.plan_action(Action::Show { day: 10 });
        app.plan_action(Action::Read { day: 10, part: 0 });
        let excerpt = app.plan_snapshot().unwrap()["excerpt"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(excerpt.starts_with("I thank my God"));
        assert!(!excerpt.contains("partnership"));
        app.plan_action(Action::Note {
            day: 10,
            body: "my reflection".into(),
        });
        app.plan_action(Action::Finish { day: 10, part: 0 });
        assert_eq!(app.plan_snapshot().unwrap()["reward"], true);
        app.study.owner = "user:other".into();
        assert_eq!(app.study.plan().note(10), "");
        assert!(!app.study.plan().full(10));
        app.study.owner = "guest".into();
        assert!(app.study.plan().full(10));
        assert_eq!(app.study.plan().note(10), "my reflection");
        app.plan_action(Action::Mark {
            day: 10,
            part: 0,
            read: false,
        });
        assert!(!app.study.plan().full(10));
    }
}
