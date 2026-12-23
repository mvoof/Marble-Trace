//! One synchronous command owner. Only owned, cancellable futures cross to Tokio.
use std::{future::Future, io};
use tokio::{runtime::Runtime, sync::oneshot};

#[derive(Debug, PartialEq)]
pub enum Event {
    Finished(&'static str),
    Failed(&'static str, String),
}

#[derive(Debug, PartialEq)]
pub struct Stopped;

pub struct Core<State, Save: FnOnce(State) -> io::Result<()>> {
    running: Option<(Runtime, State, Save)>,
}

impl<State, Save: FnOnce(State) -> io::Result<()>> Core<State, Save> {
    pub fn start(state: State, save: Save) -> io::Result<Self> {
        Ok(Self {
            running: Some((Runtime::new()?, state, save)),
        })
    }

    pub fn command<Output>(
        &mut self,
        apply: impl FnOnce(&mut State) -> Output,
    ) -> Result<Output, Stopped> {
        let (_, state, _) = self.running.as_mut().ok_or(Stopped)?;
        Ok(apply(state))
    }

    /// One completion per task. A closed receiver indicates cancellation or panic.
    /// Tasks must yield and must not run blocking work on this runtime.
    pub fn spawn(
        &self,
        name: &'static str,
        task: impl Future<Output = Result<(), String>> + Send + 'static,
    ) -> Result<oneshot::Receiver<Event>, Stopped> {
        let (runtime, _, _) = self.running.as_ref().ok_or(Stopped)?;
        let (sender, receiver) = oneshot::channel();
        runtime.spawn(async move {
            let event = match task.await {
                Ok(()) => Event::Finished(name),
                Err(message) => Event::Failed(name, message),
            };
            let _ = sender.send(event);
        });
        Ok(receiver)
    }

    /// Call on the synchronous owner thread, outside Tokio.
    pub fn shutdown(&mut self) -> io::Result<()> {
        if let Some((runtime, state, save)) = self.running.take() {
            drop(runtime);
            save(state)?;
        }
        Ok(())
    }
}
/// Complete snapshots only. Ordered measurements and partial updates must be
/// accumulated by the producer before publishing a replacement.
pub fn frames<Frame>(
    initial: Frame,
) -> (
    tokio::sync::watch::Sender<Frame>,
    tokio::sync::watch::Receiver<Frame>,
) {
    tokio::sync::watch::channel(initial)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failure_does_not_skip_cancellation_or_repeat_save() {
        let mut saves = Vec::new();
        let mut core = Core::start(1, |value| {
            saves.push(value);
            Ok(())
        })
        .unwrap();
        core.command(|value| *value += 1).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel::<()>();
        core.spawn("waiting", async move {
            std::future::pending::<()>().await;
            drop(sender);
            Ok(())
        })
        .unwrap();
        let event = core
            .spawn("broken", async { Err("offline".into()) })
            .unwrap();
        assert_eq!(
            event.blocking_recv().unwrap(),
            Event::Failed("broken", "offline".into())
        );
        core.shutdown().unwrap();
        assert!(receiver.recv().is_err());
        assert!(core.command(|_| ()).is_err());
        core.shutdown().unwrap();
        drop(core);
        assert_eq!(saves, [2]);
    }
}

#[test]
fn slow_screen_receives_the_latest_complete_frame() {
    let (publish, mut screen) = frames(0);
    publish.send_replace(1);
    publish.send_replace(2);
    assert_eq!(*screen.borrow_and_update(), 2);
    assert!(!screen.has_changed().unwrap());
}

pub mod bindings;
#[cfg(test)]
mod graph;
pub mod interaction;
pub mod profile;
pub mod screens;
pub mod shell;
pub mod telemetry;
