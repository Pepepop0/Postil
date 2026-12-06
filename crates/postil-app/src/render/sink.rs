//! Where card events go: the extension's worker, or a recorder in tests.

use postil_host::{Command, Worker};

pub trait CommandSink {
    fn send(&self, command: Command);
}

impl CommandSink for Worker {
    fn send(&self, command: Command) {
        Worker::send(self, command)
    }
}
