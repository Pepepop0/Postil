//! The notifier extensions get: the platform one, silenced while the preference is off.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use postil_host::ports::Notifier;

/// The `notifications` preference as the extension threads see it; the hub keeps it current.
pub type NotificationsFlag = Arc<AtomicBool>;

/// Forwards to `inner` only while the flag is on; otherwise the notification is dropped.
pub struct PreferenceNotifier {
    inner: Arc<dyn Notifier>,
    enabled: NotificationsFlag,
}

impl PreferenceNotifier {
    pub fn new(inner: Arc<dyn Notifier>, enabled: NotificationsFlag) -> Self {
        Self { inner, enabled }
    }
}

impl Notifier for PreferenceNotifier {
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.inner.notify(title, body)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<String>>);

    impl Notifier for Recorder {
        fn notify(&self, title: &str, _: &str) -> Result<(), String> {
            self.0.lock().unwrap().push(title.to_owned());
            Ok(())
        }
    }

    #[test]
    fn follows_the_preference_live() {
        let recorder = Arc::new(Recorder::default());
        let flag: NotificationsFlag = Arc::new(AtomicBool::new(false));
        let notifier = PreferenceNotifier::new(recorder.clone(), flag.clone());

        assert_eq!(notifier.notify("off", ""), Ok(()));
        assert!(recorder.0.lock().unwrap().is_empty());

        flag.store(true, Ordering::Relaxed);
        notifier.notify("on", "").unwrap();
        assert_eq!(*recorder.0.lock().unwrap(), ["on"]);
    }
}
