//! The settings page the host draws for this extension.

use postil_sdk::{
    ActionSpec, Choice, Section, Setting, SettingKind, SettingsSpec, Status, StatusState,
};

use crate::app_ids::TEST_CONNECTION;
use crate::jql::Filter;
use crate::settings::Settings;

fn setting(key: &str, label: &str, kind: SettingKind, default: Option<&str>) -> Setting {
    Setting {
        key: key.to_owned(),
        label: label.to_owned(),
        description: String::new(),
        kind,
        default_value: default.map(str::to_owned),
    }
}

fn choice(value: &str, label: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label.to_owned(),
    }
}

fn status(settings: &Settings) -> Status {
    let (state, message) = match (&settings.problem, &settings.base_url, &settings.email) {
        (Some(problem), _, _) => (StatusState::Error, problem.as_str()),
        (None, Some(_), Some(_)) => (StatusState::Ready, "Pronto"),
        _ => (StatusState::NeedsConfig, "Informe a URL do site e o e-mail"),
    };
    Status {
        state,
        message: message.to_owned(),
    }
}

fn account() -> Section {
    let test = ActionSpec {
        id: TEST_CONNECTION.to_owned(),
        label: "Testar conexao".to_owned(),
    };
    Section {
        label: "Conta".to_owned(),
        settings: vec![
            setting(
                "base_url",
                "URL do site",
                SettingKind::Text("https://site.atlassian.net".to_owned()),
                None,
            ),
            setting(
                "email",
                "E-mail",
                SettingKind::Text("voce@empresa.com".to_owned()),
                None,
            ),
            setting("token", "Token de API", SettingKind::Secret, None),
            setting(TEST_CONNECTION, "Conexao", SettingKind::Action(test), None),
        ],
    }
}

fn hours() -> Section {
    let steps = ["1", "5", "15", "30"].map(|minutes| choice(minutes, &format!("{minutes} min")));
    Section {
        label: "Horas".to_owned(),
        settings: vec![
            setting(
                "daily_hours",
                "Meta diaria (horas)",
                SettingKind::Text(String::new()),
                Some("8"),
            ),
            setting(
                "round_minutes",
                "Arredondar cronometro",
                SettingKind::Segmented(steps.to_vec()),
                Some("5"),
            ),
            setting("timer", "Cronometro", SettingKind::Toggle, Some("true")),
        ],
    }
}

fn filters() -> Section {
    let options = Filter::BUILT_IN
        .into_iter()
        .map(|filter| choice(filter.slug(), &filter.label(&[])))
        .collect();
    Section {
        label: "Filtros".to_owned(),
        settings: vec![setting(
            "default_filter",
            "Filtro inicial",
            SettingKind::Select(options),
            Some(Filter::default().slug()),
        )],
    }
}

pub fn spec(settings: &Settings) -> SettingsSpec {
    SettingsSpec {
        status: Some(status(settings)),
        sections: vec![account(), hours(), filters()],
    }
}
