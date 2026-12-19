//! The five views over the task list: which tasks, in which groups and order.

use crate::date::{Date, Hm, Local};
use crate::labels::group_header;
use crate::task::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Today,
    Agenda,
    Soon,
    All,
    Done,
}

pub const VIEWS: [View; 5] = [View::Today, View::Agenda, View::Soon, View::All, View::Done];

impl View {
    pub fn id(self) -> &'static str {
        match self {
            Self::Today => "hoje",
            Self::Agenda => "agenda",
            Self::Soon => "embreve",
            Self::All => "todas",
            Self::Done => "concluidas",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => "Hoje",
            Self::Agenda => "Agenda",
            Self::Soon => "Em breve",
            Self::All => "Todas",
            Self::Done => "Concluídas",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        VIEWS.into_iter().find(|view| view.id() == id)
    }

    pub fn empty_text(self) -> &'static str {
        match self {
            Self::Today => "Nada para hoje.",
            Self::Agenda => "Tarefas com hora ou lembretes de hoje aparecem aqui.",
            Self::Soon => "Tarefas com data futura aparecem aqui.",
            Self::All => "Nenhuma tarefa pendente.",
            Self::Done => "As tarefas feitas ficam aqui.",
        }
    }
}

#[derive(Debug)]
pub struct Group<'a> {
    pub title: String,
    pub tasks: Vec<&'a Task>,
}

fn group(title: impl Into<String>, tasks: Vec<&Task>) -> Group<'_> {
    Group {
        title: title.into(),
        tasks,
    }
}

/// Pending tasks (past events excluded) in display order.
fn pending(tasks: &[Task], today: Date) -> Vec<&Task> {
    let mut pending: Vec<&Task> = tasks.iter().filter(|task| task.is_pending(today)).collect();
    pending.sort_by_key(|task| task.sort_key(today));
    pending
}

fn finished(tasks: &[Task]) -> Vec<&Task> {
    let mut done: Vec<&Task> = tasks.iter().filter(|task| task.done).collect();
    done.sort_by_key(|task| std::cmp::Reverse(task.done_at.unwrap_or(0)));
    done
}

/// Whether to list the tasks finished today under Hoje.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub completed_in_today: bool,
}

/// The non-empty groups of `view`, in display order.
pub fn build<'a>(tasks: &'a [Task], view: View, local: Local, options: Options) -> Vec<Group<'a>> {
    let today = local.today();
    let groups = match view {
        View::Today => today_groups(tasks, local, options),
        View::Agenda => agenda_groups(tasks, local),
        View::Soon => soon_groups(tasks, local),
        View::All => all_groups(tasks, today),
        View::Done => done_groups(tasks, today),
    };
    groups
        .into_iter()
        .filter(|group| !group.tasks.is_empty())
        .collect()
}

fn today_groups<'a>(tasks: &'a [Task], local: Local, options: Options) -> Vec<Group<'a>> {
    let today = local.today();
    let mut late = Vec::new();
    let mut due = Vec::new();
    for task in pending(tasks, today) {
        match task.effective_date(today) {
            Some(date) if date < today => late.push(task),
            Some(date) if date == today => due.push(task),
            _ => {}
        }
    }
    let mut groups = vec![group("Atrasadas", late), group("Hoje", due)];
    if options.completed_in_today {
        let done_today = finished(tasks)
            .into_iter()
            .filter(|task| task.done_at.is_some_and(|at| local.day_of(at) == today))
            .collect();
        groups.push(group("Concluídas hoje", done_today));
    }
    groups
}

/// Each task once, at its next time still ahead today, else its last (group `Já passou`).
fn agenda_groups<'a>(tasks: &'a [Task], local: Local) -> Vec<Group<'a>> {
    let today = local.today();
    let now = local.time_now();
    let mut slots: Vec<(bool, Hm, &Task)> = Vec::new();
    for task in pending(tasks, today) {
        let times = task.times();
        if task.effective_date(today) != Some(today) || times.is_empty() {
            continue;
        }
        match times.iter().find(|time| **time >= now) {
            Some(time) => slots.push((false, *time, task)),
            None => slots.push((true, times[times.len() - 1], task)),
        }
    }
    slots.sort_by_key(|(passed, time, _)| (*passed, *time));
    let mut groups: Vec<Group<'a>> = Vec::new();
    for (passed, time, task) in slots {
        let title = if passed {
            "Já passou".to_owned()
        } else {
            time.to_string()
        };
        match groups.last_mut() {
            Some(last) if last.title == title => last.tasks.push(task),
            _ => groups.push(group(title, vec![task])),
        }
    }
    groups
}

fn soon_groups<'a>(tasks: &'a [Task], local: Local) -> Vec<Group<'a>> {
    let today = local.today();
    let mut groups: Vec<(Date, Group<'a>)> = Vec::new();
    for task in pending(tasks, today) {
        let Some(date) = task.effective_date(today).filter(|date| *date > today) else {
            continue;
        };
        match groups.last_mut() {
            Some((last, group)) if *last == date => group.tasks.push(task),
            _ => groups.push((date, group(group_header(date, local), vec![task]))),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

fn all_groups(tasks: &[Task], today: Date) -> Vec<Group<'_>> {
    let (mut late, mut due, mut next, mut undated) = (vec![], vec![], vec![], vec![]);
    for task in pending(tasks, today) {
        match task.effective_date(today) {
            None => undated.push(task),
            Some(date) if date < today => late.push(task),
            Some(date) if date == today => due.push(task),
            Some(_) => next.push(task),
        }
    }
    vec![
        group("Atrasadas", late),
        group("Hoje", due),
        group("Próximos dias", next),
        group("Sem data", undated),
    ]
}

fn done_groups(tasks: &[Task], today: Date) -> Vec<Group<'_>> {
    let past_events = tasks
        .iter()
        .filter(|task| !task.done && task.is_past_event(today))
        .collect();
    vec![
        group("Concluídas", finished(tasks)),
        group("Eventos passados", past_events),
    ]
}

/// Tasks due today or overdue, for the `Hoje` counter and the morning summary.
pub fn due_count(tasks: &[Task], today: Date) -> usize {
    tasks
        .iter()
        .filter(|task| task.is_pending(today))
        .filter(|task| task.effective_date(today).is_some_and(|date| date <= today))
        .count()
}

/// Every pending task.
pub fn pending_count(tasks: &[Task], today: Date) -> usize {
    tasks.iter().filter(|task| task.is_pending(today)).count()
}

/// Pending tasks whose effective date is before today.
pub fn late_count(tasks: &[Task], today: Date) -> usize {
    tasks
        .iter()
        .filter(|task| task.is_pending(today))
        .filter(|task| task.effective_date(today).is_some_and(|date| date < today))
        .count()
}
