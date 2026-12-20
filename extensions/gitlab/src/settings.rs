//! The settings page and the pieces behind its connection test.

use postil_sdk::{
    ActionSpec, Card, Field, Notice, Section, Setting, SettingKind, SettingsSpec, Status,
    StatusState, config_value, text_card,
};

use crate::mapping;

pub const TEST_CONNECTION: &str = "test-connection";

/// The `config.toml` values the extension reads.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub base_url: Option<String>,
}

impl Config {
    pub fn from_fields(fields: &[Field]) -> Self {
        let base_url = config_value(fields, "base_url")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        Self { base_url }
    }
}

fn setting(key: &str, label: &str, description: &str, kind: SettingKind) -> Setting {
    Setting {
        key: key.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind,
        default_value: None,
    }
}

fn status(config: &Config) -> Status {
    match config.base_url {
        Some(_) => Status {
            state: StatusState::Ready,
            message: "Pronto".to_owned(),
        },
        None => Status {
            state: StatusState::NeedsConfig,
            message: "Informe a URL do GitLab".to_owned(),
        },
    }
}

pub fn spec(config: &Config) -> SettingsSpec {
    let test = ActionSpec {
        id: TEST_CONNECTION.to_owned(),
        label: "Testar conexao".to_owned(),
    };
    SettingsSpec {
        status: Some(status(config)),
        sections: vec![Section {
            label: "Conta".to_owned(),
            settings: vec![
                setting(
                    "base_url",
                    "URL do GitLab",
                    "Endereço da instância, sem /api.",
                    SettingKind::Text("https://gitlab.com".to_owned()),
                ),
                setting(
                    "token",
                    "Token de acesso",
                    "Token pessoal com o escopo read_api.",
                    SettingKind::Secret,
                ),
                setting(
                    TEST_CONNECTION,
                    "Conexão",
                    "Consulta o usuário da conta (somente leitura).",
                    SettingKind::Action(test),
                ),
            ],
        }],
    }
}

/// The text shown next to the test button, from the answer of `GET /api/v4/user`.
pub fn connection_notice(user: Result<Vec<u8>, String>) -> String {
    let parsed = user
        .and_then(|body| mapping::parse_name(&body).map_err(|e| mapping::label_error("user", e)));
    match parsed {
        Ok(name) => format!("Conectado como {name}"),
        Err(error) => error,
    }
}

/// A card that carries only the connection notice.
pub fn notice_card(text: String) -> Card {
    let mut card = text_card("GitLab", text.clone());
    card.notice = Some(Notice { text, action: None });
    card
}
