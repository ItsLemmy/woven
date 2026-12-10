use gpui::App;

use super::super::kept::log::Record;
use super::super::model::{Item, Part};
use super::{Agents, Road, Task};

const TEMPLATE_MOST: usize = 200_000;
const BYTES_A_TOKEN: usize = 4;
const WINDOW_SHARE: usize = 4;

impl Agents {
    pub(super) fn take_switch(&mut self, agent: &str, cx: &App) {
        let Some(task) = self.task(agent).filter(|task| task.switched.is_some()) else {
            return;
        };
        let records = self.records_of(task, cx);
        let Some(task) = self.task_mut(agent) else {
            return;
        };
        let Some(from) = task.switched.take() else {
            return;
        };
        match (&from, &task.road) {
            (Road::Loop { .. }, Some(Road::Program(_))) => {
                task.loop_left = (task.transcript.clone()).map(|items| (items, records.len()));
            }
            (Road::Program(_), Some(to)) => {
                let seen = match to {
                    Road::Loop { .. } => task.loop_left.take(),
                    Road::Program(_) => None,
                };
                let (mut items, at) = seen
                    .filter(|(_, at)| *at <= records.len())
                    .unwrap_or_default();
                items.extend(carried(&records[at..]));
                task.transcript = Some(items);
            }
            _ => {}
        }
    }

    pub(super) fn first_again(
        &self,
        task: &Task,
        text: &str,
        last: Option<&str>,
        cx: &App,
    ) -> String {
        let Some(Road::Program(cli)) = task.road else {
            return super::conversation_to(task, last);
        };
        let most = template_most(cli.caps().context);
        match &task.transcript {
            Some(items) => template(items, text, most),
            None if self.kept_log(task).is_some() => {
                let mut items = carried(&self.records_of(task, cx));
                if matches!(items.last(), Some(Item::User(_))) {
                    items.pop();
                }
                template(&items, text, most)
            }
            None => super::conversation_to(task, last),
        }
    }

    fn records_of(&self, task: &Task, cx: &App) -> Vec<Record> {
        let mut records = self.kept_log(task).unwrap_or_default().to_vec();
        records.extend(self.log_of(task, cx));
        records
    }
}

fn template_most(context: u32) -> usize {
    match context as usize * BYTES_A_TOKEN / WINDOW_SHARE {
        0 => TEMPLATE_MOST,
        most => most,
    }
}

fn carried(records: &[Record]) -> Vec<Item> {
    let mut page: Option<&str> = None;
    (records.iter())
        .filter_map(|record| match record {
            Record::You(text) => Some(Item::User(vec![Part::Text(text.clone())])),
            Record::Said(text) | Record::Aside(text) | Record::Answer { text, .. } => {
                Some(Item::Said(text.clone()))
            }
            Record::Fold { .. } => {
                page = None;
                None
            }
            Record::Page(title) => {
                page = Some(title.as_str());
                None
            }
            Record::Step {
                words,
                came,
                failed,
                ..
            } => Some(Item::Said(step(page, words, came, *failed))),
            Record::Chip(_) | Record::Ilo(_) => None,
        })
        .collect()
}

fn step(page: Option<&str>, words: &str, came: &str, failed: bool) -> String {
    let mut step = String::from("(Step");
    if failed {
        step.push_str(" that failed");
    }
    if let Some(page) = page.filter(|page| !page.is_empty()) {
        step.push_str(&format!(" on {page}"));
    }
    step.push_str(&format!(": {words}"));
    if !came.is_empty() {
        step.push_str(&format!(" → {came}"));
    }
    step.push(')');
    step
}

pub(super) fn template(items: &[Item], text: &str, most: usize) -> String {
    let lines: Vec<String> = items.iter().filter_map(line).collect();
    let mut kept = 0;
    let mut size = text.len();
    for line in lines.iter().rev() {
        if size + line.len() + 2 > most {
            break;
        }
        size += line.len() + 2;
        kept += 1;
    }
    let left = lines.len() - kept;
    let mut first = String::from(
        "You're taking over this thread from another assistant. Here it is so far, oldest \
         first: what I said, what was said back, and each step taken in the browser with what \
         came of it. Go on from it.",
    );
    if left > 0 {
        first.push_str(&format!(
            "\n\n({left} earlier {} left out to fit.)",
            if left == 1 { "entry is" } else { "entries are" }
        ));
    }
    for line in &lines[left..] {
        first.push_str("\n\n");
        first.push_str(line);
    }
    first.push_str(&format!("\n\nMe: {text}"));
    first
}

fn line(item: &Item) -> Option<String> {
    let parts = |parts: &[Part]| -> String {
        let said: Vec<&str> = (parts.iter())
            .map(|part| match part {
                Part::Text(text) => text.as_str(),
                Part::Image { .. } => "[a picture]",
            })
            .collect();
        said.join("\n")
    };
    Some(match item {
        Item::User(said) => format!("Me: {}", parts(said)),
        Item::Said(text) => format!("You: {text}"),
        Item::Thought(_) => return None,
        Item::Call { id, name, args } => format!("You called {name} ({id}): {args}"),
        Item::Result {
            id,
            parts: said,
            error,
        } => match error {
            true => format!("It failed ({id}): {}", parts(said)),
            false => format!("It gave ({id}): {}", parts(said)),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Item {
        Item::Said(text.into())
    }

    #[test]
    fn the_template_keeps_the_newest_whole_entries_that_fit_and_counts_the_rest() {
        let long = "x".repeat(TEMPLATE_MOST / 2);
        let items = [said(&long), said(&long), said("The flight is at nine.")];
        let first = template(&items, "Is it on time?", TEMPLATE_MOST);
        assert!(first.len() <= TEMPLATE_MOST + 1000, "{}", first.len());
        assert!(first.contains("(1 earlier entry is left out to fit.)"));
        assert_eq!(first.matches(&long).count(), 1, "whole entries only");
        assert!(first.ends_with("You: The flight is at nine.\n\nMe: Is it on time?"));
        let all = template(&[said("Hi")], "Go", TEMPLATE_MOST);
        assert!(!all.contains("left out"), "{all}");
    }

    #[test]
    fn the_steps_taken_go_over_with_their_page_and_what_came_of_them() {
        let records = [
            Record::You("Book the table".into()),
            Record::Chip("Menu".into()),
            Record::Fold { took: None },
            Record::Page("tables.example".into()),
            Record::Step {
                glyph: "icons/mouse-pointer-2.svg",
                words: "Clicked Eight".into(),
                came: "Free at eight".into(),
                failed: false,
            },
            Record::Step {
                glyph: "icons/type.svg",
                words: "Typed a name".into(),
                came: String::new(),
                failed: true,
            },
            Record::Aside("Trying again.".into()),
            Record::Ilo("Switched".into()),
            Record::Answer {
                text: "Booked.".into(),
                at: "20:00".into(),
            },
        ];
        let first = template(&carried(&records), "Thanks", TEMPLATE_MOST);
        let lines: Vec<&str> = first.split("\n\n").skip(1).collect();
        assert_eq!(
            lines,
            [
                "Me: Book the table",
                "You: (Step on tables.example: Clicked Eight → Free at eight)",
                "You: (Step that failed on tables.example: Typed a name)",
                "You: Trying again.",
                "You: Booked.",
                "Me: Thanks",
            ]
        );
    }

    #[test]
    fn the_template_fits_a_share_of_the_programs_window_or_the_old_limit_without_one() {
        assert_eq!(template_most(0), TEMPLATE_MOST);
        assert_eq!(template_most(200_000), 200_000);
        assert_eq!(template_most(1_000_000), 1_000_000);
        for caps in crate::agents::provider::PROVIDERS {
            assert!(template_most(caps.context) >= TEMPLATE_MOST, "{}", caps.id);
        }
    }
}
