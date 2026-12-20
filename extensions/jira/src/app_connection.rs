//! The connection test: who the credentials belong to.

use crate::app::App;
use crate::client::{Answer, status_text};
use crate::endpoints::{Api, Request};
use crate::model::Myself;

impl App {
    /// The settings button: like the list button, but a missing `base_url` is a notice too.
    pub(crate) fn settings_test_connection(&mut self) {
        if let Err(error) = self.test_connection() {
            self.notice = Some(format!("Falha na conexão: {error}"));
        }
    }
    /// The outcome, good or bad, is a notice; only a missing `base_url` is an error.
    pub(crate) fn test_connection(&mut self) -> Result<(), String> {
        let base = self.settings.base()?;
        let request = Request::Whoami(Api::for_base(base));
        let answer: Result<Answer<Myself>, String> = self.client.answer("myself", base, &request);
        self.notice = Some(match answer {
            Ok(Ok(me)) => format!(
                "Conectado como {}",
                me.display_name.unwrap_or(me.account_id)
            ),
            Ok(Err(status)) => format!("Falha na conexão: {}", status_text(status)),
            Err(error) => format!("Falha na conexão: {error}"),
        });
        Ok(())
    }
}
