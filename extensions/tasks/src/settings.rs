//! The `config.toml` keys and the UTC offset the host passes in `init`.

use postil_sdk::{
    Choice, Field, Section, Setting, SettingKind, SettingsSpec, Status, StatusState, config_value,
};

const MAX_LEAD_MINUTES: u32 = 240;
const LEAD_CHOICES: [u32; 6] = [0, 5, 10, 15, 30, 60];

#[derive(Debug, Clone)]
pub struct Settings {
    pub offset: i32,
    pub reminder_lead_minutes: u32,
    pub morning_summary: bool,
    pub completed_in_today: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            offset: 0,
            reminder_lead_minutes: 0,
            morning_summary: true,
            completed_in_today: true,
        }
    }
}

fn flag(fields: &[Field], key: &str) -> bool {
    config_value(fields, key) != Some("false")
}

impl Settings {
    pub fn from_fields(fields: &[Field]) -> Self {
        let lead = config_value(fields, "reminder_lead_minutes")
            .and_then(|value| value.trim().parse::<u32>().ok())
            .unwrap_or(0);
        Self {
            offset: config_value(fields, "host.utc_offset_secs")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            reminder_lead_minutes: lead.min(MAX_LEAD_MINUTES),
            morning_summary: flag(fields, "morning_summary"),
            completed_in_today: flag(fields, "completed_in_today"),
        }
    }
}

impl Settings {
    /// The settings after the user confirmed a change. The UTC offset is a host value that may
    /// be missing from the change, so the current one stays.
    pub fn changed(&self, fields: &[Field]) -> Self {
        let mut next = Self::from_fields(fields);
        if config_value(fields, "host.utc_offset_secs").is_none() {
            next.offset = self.offset;
        }
        next
    }
}

fn toggle(key: &str, label: &str, description: &str) -> Setting {
    Setting {
        key: key.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind: SettingKind::Toggle,
        default_value: Some("true".to_owned()),
    }
}

fn lead_setting() -> Setting {
    let choices = LEAD_CHOICES
        .iter()
        .map(|minutes| Choice {
            value: minutes.to_string(),
            label: format!("{minutes} min"),
        })
        .collect();
    Setting {
        key: "reminder_lead_minutes".to_owned(),
        label: "Antecedência do lembrete".to_owned(),
        description: "Quanto antes do horário da tarefa o aviso aparece.".to_owned(),
        kind: SettingKind::Segmented(choices),
        default_value: Some("0".to_owned()),
    }
}

/// The settings page of the extension; the values live in `config.toml`.
pub fn spec() -> SettingsSpec {
    SettingsSpec {
        status: Some(Status {
            state: StatusState::Ready,
            message: "Pronto".to_owned(),
        }),
        sections: vec![
            Section {
                label: "Lembretes".to_owned(),
                settings: vec![
                    lead_setting(),
                    toggle(
                        "morning_summary",
                        "Resumo da manhã",
                        "Uma notificação de manhã com as tarefas do dia.",
                    ),
                ],
            },
            Section {
                label: "Tarefas".to_owned(),
                settings: vec![toggle(
                    "completed_in_today",
                    "Concluídas em Hoje",
                    "Mostra as tarefas concluídas hoje no fim da lista Hoje.",
                )],
            },
        ],
    }
}
