//! Reminders and the morning summary through the real `App`, a fake notifier and a set clock.
//! Monday 2026-11-30 10:00 (UTC-3) unless a test says otherwise.

mod common;

use common::{FakeStorage, Harness};

const TASK_FILE: &str = "tasks.json";

fn store(storage: &FakeStorage, tasks: &str) {
    storage.put(TASK_FILE, &format!(r#"{{"version":1,"tasks":[{tasks}]}}"#));
}

fn task_json(id: &str, extra: &str) -> String {
    format!(r#"{{"id":"{id}","title":"{id}","created":1,{extra}}}"#)
}

#[test]
fn reminder_fires_once_inside_window() {
    let mut h = Harness::new();
    h.add("Reunião hoje 10h30");
    h.refresh();
    assert!(h.notifier.sent().is_empty(), "before the time");

    h.set_now("2026-11-30", "10:30");
    h.refresh();
    let sent = h.notifier.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "Lembrete: Reunião");
    assert_eq!(sent[0].1, "Hoje · 10:30");

    h.refresh();
    h.set_now("2026-11-30", "13:00");
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1, "once");
}

#[test]
fn reminder_window_closes_after_six_hours() {
    let storage = FakeStorage::default();
    store(
        &storage,
        &format!(
            "{},{}",
            task_json("just-outside", r#""date":"2026-11-30","time":"04:00""#),
            task_json("just-inside", r#""date":"2026-11-30","time":"04:01""#)
        ),
    );
    let h = Harness::over(storage, &[("morning_summary", "false")]);
    assert_eq!(h.notifier.titles(), ["Lembrete: just-inside"]);
}

#[test]
fn overdue_reminders_fire_once_on_start() {
    let storage = FakeStorage::default();
    store(
        &storage,
        &task_json("late", r#""date":"2026-11-30","time":"08:00""#),
    );
    let mut h = Harness::over(storage.clone(), &[("morning_summary", "false")]);
    assert_eq!(h.notifier.titles(), ["Lembrete: late"]);
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1);

    let restarted = Harness::over(storage, &[("morning_summary", "false")]);
    assert!(
        restarted.notifier.sent().is_empty(),
        "already notified before the restart"
    );
}

#[test]
fn reminder_key_ignores_lead() {
    let storage = FakeStorage::default();
    let mut h = Harness::over(
        storage.clone(),
        &[
            ("reminder_lead_minutes", "30"),
            ("morning_summary", "false"),
        ],
    );
    h.add("Dentista hoje 11h");
    let id = h.task("Dentista").id;
    h.set_now("2026-11-30", "10:30");
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1);
    let state = storage.json("reminders.json");
    let keys: Vec<&String> = state["notified"].as_object().expect("map").keys().collect();
    assert_eq!(keys, [&format!("{id}@2026-11-30 11:00")]);

    let mut again = Harness::over(
        storage,
        &[
            ("reminder_lead_minutes", "60"),
            ("morning_summary", "false"),
        ],
    );
    again.set_now("2026-11-30", "11:00");
    again.refresh();
    assert!(
        again.notifier.sent().is_empty(),
        "same key under another lead"
    );
}

#[test]
fn completed_or_dateless_tasks_have_no_reminder() {
    let storage = FakeStorage::default();
    store(
        &storage,
        &[
            task_json(
                "done",
                r#""date":"2026-11-30","time":"09:00","done":true,"done_at":5"#,
            ),
            task_json("dateless", r#""time":"09:00""#),
            task_json(
                "dateless-multi",
                r#""time":"09:00","reminders":["09:00","09:30"]"#,
            ),
        ]
        .join(","),
    );
    let mut h = Harness::over(storage, &[("morning_summary", "false")]);
    h.refresh();
    assert!(h.notifier.sent().is_empty());

    h.add("Pendente hoje 10h30");
    let id = h.task("Pendente").id;
    h.send(postil_sdk::Event::ItemToggled(id));
    h.set_now("2026-11-30", "10:31");
    h.refresh();
    assert!(h.notifier.sent().is_empty(), "completed before its time");
}

#[test]
fn failed_notify_is_retried() {
    let mut h = Harness::with_config(&[("morning_summary", "false")]);
    h.add("Tomar remédio hoje 9h30");
    h.notifier.fail(true);
    h.refresh();
    assert!(h.notifier.sent().is_empty());
    assert!(
        h.storage
            .text("reminders.json")
            .is_none_or(|text| !text.contains("@2026")),
        "no key is saved for a failed notification"
    );

    h.notifier.fail(false);
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1);
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1);
}

#[test]
fn reminder_respects_lead_minutes() {
    let mut h = Harness::with_config(&[
        ("reminder_lead_minutes", "15"),
        ("morning_summary", "false"),
    ]);
    h.add("Aula hoje 10h30");
    h.set_now("2026-11-30", "10:14");
    h.refresh();
    assert!(h.notifier.sent().is_empty());
    h.set_now("2026-11-30", "10:15");
    h.refresh();
    let sent = h.notifier.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, "Em 15 min · Hoje · 10:30");
}

#[test]
fn lead_minutes_are_clamped_and_invalid_means_zero() {
    let mut far = Harness::with_config(&[
        ("reminder_lead_minutes", "999"),
        ("morning_summary", "false"),
    ]);
    far.add("Voo hoje 14h");
    far.refresh();
    assert_eq!(
        far.notifier.sent().len(),
        1,
        "clamped to 240 minutes: 10:00 is the earliest"
    );

    let mut bad = Harness::with_config(&[
        ("reminder_lead_minutes", "abc"),
        ("morning_summary", "false"),
    ]);
    bad.add("Voo hoje 10h01");
    bad.refresh();
    assert!(bad.notifier.sent().is_empty());
}

#[test]
fn reminders_describe_events_repeats_and_priority() {
    let storage = FakeStorage::default();
    store(
        &storage,
        &[
            task_json(
                "gym",
                r#""date":"2026-11-20","time":"09:00","reminders":["09:00","09:30"],"repeat":"diario","priority":1"#,
            ),
            task_json("party", r#""date":"2026-11-30","time":"09:45","event":true"#),
        ]
        .join(","),
    );
    let h = Harness::over(storage, &[("morning_summary", "false")]);
    let sent = h.notifier.sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[0].0, "Lembrete: gym");
    assert_eq!(
        sent[0].1,
        "Hoje · 09:00 · lembrete 1 de 2 · Todo dia · Urgente"
    );
    assert_eq!(
        sent[1].1,
        "Hoje · 09:30 · lembrete 2 de 2 · Todo dia · Urgente"
    );
    assert_eq!(
        sent[2],
        ("Evento: party".to_owned(), "Hoje · 09:45".to_owned())
    );
}

#[test]
fn morning_summary_once_per_day_after_8() {
    let storage = FakeStorage::default();
    store(
        &storage,
        &[
            task_json("today", r#""date":"2026-11-30""#),
            task_json("late", r#""date":"2026-11-29""#),
            task_json("later", r#""date":"2026-12-05""#),
        ]
        .join(","),
    );
    let mut h = Harness::over_at(storage.clone(), ("2026-11-30", "07:59"), &[]);
    assert!(h.notifier.sent().is_empty(), "before 08:00");

    h.set_now("2026-11-30", "08:00");
    h.refresh();
    assert_eq!(
        h.notifier.sent(),
        [(
            "Bom dia!".to_owned(),
            "2 tarefas para hoje (1 atrasada)".to_owned()
        )]
    );
    h.refresh();
    h.set_now("2026-11-30", "15:00");
    h.refresh();
    assert_eq!(h.notifier.sent().len(), 1, "once a day");

    let mut restarted = Harness::over_at(storage.clone(), ("2026-11-30", "16:00"), &[]);
    restarted.refresh();
    assert!(restarted.notifier.sent().is_empty(), "the day was saved");

    restarted.set_now("2026-12-01", "07:00");
    restarted.refresh();
    assert!(restarted.notifier.sent().is_empty());
    restarted.set_now("2026-12-01", "08:05");
    restarted.refresh();
    assert_eq!(
        restarted.notifier.sent()[0].1,
        "2 tarefas para hoje (2 atrasadas)"
    );
}

#[test]
fn morning_summary_marks_the_day_without_notifying_when_nothing_is_due() {
    let storage = FakeStorage::default();
    store(&storage, &task_json("later", r#""date":"2026-12-05""#));
    let h = Harness::over(storage.clone(), &[]);
    assert!(h.notifier.sent().is_empty());
    assert_eq!(storage.json("reminders.json")["summary_day"], "2026-11-30");
}

#[test]
fn morning_summary_can_be_turned_off_and_retries_after_a_failure() {
    let storage = FakeStorage::default();
    store(&storage, &task_json("today", r#""date":"2026-11-30""#));
    let off = Harness::over(storage.clone(), &[("morning_summary", "false")]);
    assert!(off.notifier.sent().is_empty());

    let failing = Harness::over_at(storage.clone(), ("2026-11-30", "07:00"), &[]);
    failing.notifier.fail(true);
    let mut failing = failing;
    failing.set_now("2026-11-30", "09:00");
    failing.refresh();
    assert!(failing.notifier.sent().is_empty());
    failing.notifier.fail(false);
    failing.refresh();
    assert_eq!(failing.notifier.sent()[0].1, "1 tarefa para hoje");
}
