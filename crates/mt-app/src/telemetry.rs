//! The SDK handle and the mutable projection never leave their owner thread.
use crate::screens::{RuleContext, SwitchCar, SwitchSituation};
use mt_model::pit::pit_command::PitCommandRequest;
use mt_sim_iracing::native::Native;
use mt_source::{
    live::{Live, Target},
    SourceFrame, SourceReadResult,
};
use mt_telemetry::{
    native::{Clock, Demand, Screen},
    settings::{SettingsError, TelemetrySettings},
};
use std::{
    io,
    sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, watch};

const CAPACITY: usize = 32;
const RETRY: Duration = Duration::from_secs(1);
const READ_TIMEOUT_MS: u32 = 100;
const TELEMETRY_GAP: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionStatus {
    Idle,
    Waiting,
    Connected,
}

#[derive(Clone, Debug)]
pub struct SwitchObservation {
    pub situation: SwitchSituation,
    pub cars: Vec<SwitchCar>,
}

enum Request {
    Subscribe(Demand, oneshot::Sender<Screen>),
    Configure(
        TelemetrySettings,
        oneshot::Sender<Result<(), SettingsError>>,
    ),
    Order(
        Target,
        PitCommandRequest,
        oneshot::Sender<Result<(), String>>,
    ),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Admission {
    Full,
    Stopped,
}

/// Counts application-level waits, not OS scheduler context switches.
#[derive(Debug, Default)]
pub struct Activity {
    pub requests: u64,
    pub reads: u64,
    pub retry_timeouts: u64,
}

pub struct Telemetry {
    sender: Option<SyncSender<Request>>,
    thread: Option<JoinHandle<Activity>>,
    stop: SyncSender<()>,
    status: watch::Receiver<ConnectionStatus>,
    situation: watch::Receiver<Option<SwitchObservation>>,
}

impl Telemetry {
    pub fn start() -> io::Result<Self> {
        let (sender, requests) = sync_channel(CAPACITY);
        let (stop, shutdown) = sync_channel(1);
        let (publish_status, status) = watch::channel(ConnectionStatus::Idle);
        let (publish_situation, situation) = watch::channel(None);
        let thread = thread::Builder::new()
            .name("native-telemetry".into())
            .spawn(move || run(requests, shutdown, publish_status, publish_situation))?;
        Ok(Self {
            sender: Some(sender),
            thread: Some(thread),
            stop,
            status,
            situation,
        })
    }

    pub fn status(&self) -> watch::Receiver<ConnectionStatus> {
        self.status.clone()
    }
    pub fn situation(&self) -> watch::Receiver<Option<SwitchObservation>> {
        self.situation.clone()
    }
    fn submit<Reply>(
        &self,
        request: impl FnOnce(oneshot::Sender<Reply>) -> Request,
    ) -> Result<oneshot::Receiver<Reply>, Admission> {
        let (send, reply) = oneshot::channel();
        self.sender
            .as_ref()
            .ok_or(Admission::Stopped)?
            .try_send(request(send))
            .map_err(|error| match error {
                TrySendError::Full(_) => Admission::Full,
                TrySendError::Disconnected(_) => Admission::Stopped,
            })?;
        Ok(reply)
    }
    pub fn subscribe(&self, demand: Demand) -> Result<oneshot::Receiver<Screen>, Admission> {
        self.submit(|send| Request::Subscribe(demand, send))
    }
    pub fn configure(
        &self,
        settings: TelemetrySettings,
    ) -> Result<oneshot::Receiver<Result<(), SettingsError>>, Admission> {
        self.submit(|send| Request::Configure(settings, send))
    }
    pub fn order(
        &self,
        target: Target,
        command: PitCommandRequest,
    ) -> Result<oneshot::Receiver<Result<(), String>>, Admission> {
        self.submit(|send| Request::Order(target, command, send))
    }
    pub fn shutdown(mut self) -> thread::Result<Activity> {
        self.finish()
    }
    fn finish(&mut self) -> thread::Result<Activity> {
        let _ = self.stop.try_send(());
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            return thread.join();
        }
        Ok(Activity::default())
    }
}
impl Drop for Telemetry {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

fn handle(request: Request, clock: &mut Clock, source: Option<&mut Native<'_>>) {
    match request {
        Request::Subscribe(demand, reply) => {
            let _ = reply.send(clock.subscribe(demand));
        }
        Request::Configure(settings, reply) => {
            let _ = reply.send(clock.configure(settings));
        }
        Request::Order(target, command, reply) => {
            let result = match source {
                Some(source) => source.dispatch(target, |sim| sim.send_pit_order(&[command])),
                None => Err("source unavailable".into()),
            };
            let _ = reply.send(result);
        }
    }
}

fn run(
    requests: Receiver<Request>,
    shutdown: Receiver<()>,
    status: watch::Sender<ConnectionStatus>,
    situation: watch::Sender<Option<SwitchObservation>>,
) -> Activity {
    let mut activity = Activity::default();
    let origin = Instant::now();
    let mut live = Live::default();
    let mut clock = Clock::default();
    let empty = SourceFrame::default();
    while shutdown.try_recv().is_err() {
        if let Some(mut source) = Native::connect(&mut live, origin) {
            publish_status(&status, ConnectionStatus::Waiting);
            let mut last_frame = Instant::now();
            loop {
                if shutdown.try_recv().is_ok() {
                    return activity;
                }
                activity.reads += 1;
                let read = source.read_frame(READ_TIMEOUT_MS);
                if shutdown.try_recv().is_ok() {
                    return activity;
                }
                for request in requests.try_iter().take(CAPACITY) {
                    if shutdown.try_recv().is_ok() {
                        return activity;
                    }
                    activity.requests += 1;
                    handle(request, &mut clock, Some(&mut source));
                }
                match read {
                    SourceReadResult::Frame(frame) => {
                        last_frame = Instant::now();
                        publish_status(&status, ConnectionStatus::Connected);
                        publish_situation(&situation, &frame, source.parsed());
                        clock.tick_session(
                            source.live(),
                            &frame,
                            source.parsed(),
                            source.capabilities(),
                        );
                    }
                    SourceReadResult::NotReady => {
                        if last_frame.elapsed() >= TELEMETRY_GAP {
                            publish_status(&status, ConnectionStatus::Waiting);
                            situation.send_if_modified(|previous| previous.take().is_some());
                        }
                        clock.tick(source.live(), &empty);
                    }
                    SourceReadResult::Disconnected => {
                        publish_status(&status, ConnectionStatus::Idle);
                        situation.send_if_modified(|previous| previous.take().is_some());
                        clock.tick(source.live(), &empty);
                        break;
                    }
                }
            }
        }
        let retry = Instant::now() + RETRY;
        while Instant::now() < retry {
            if shutdown.try_recv().is_ok() {
                return activity;
            }
            match requests.recv_timeout(retry.saturating_duration_since(Instant::now())) {
                Ok(request) => {
                    activity.requests += 1;
                    handle(request, &mut clock, None)
                }
                Err(RecvTimeoutError::Disconnected) => return activity,
                Err(RecvTimeoutError::Timeout) => {
                    activity.retry_timeouts += 1;
                    break;
                }
            }
        }
    }
    activity
}

fn publish_situation(
    out: &watch::Sender<Option<SwitchObservation>>,
    frame: &SourceFrame,
    parsed: Option<&mt_source::ParsedSession>,
) {
    let snapshot = parsed.map(|session| &session.snapshot);
    let session = snapshot.and_then(|snapshot| {
        let index = usize::try_from(
            frame
                .session
                .session_num
                .unwrap_or(snapshot.current_session_num),
        )
        .ok()?;
        snapshot
            .sessions
            .get(index)
            .map(|entry| &entry.session_type)
    });
    let car = snapshot.and_then(|snapshot| {
        let index = frame
            .session
            .player_car_idx
            .unwrap_or(snapshot.player_car_idx);
        snapshot
            .cars
            .iter()
            .find(|car| car.car_idx == index && !car.is_pace_car)
    });
    let context = RuleContext::from_sim(frame.car_status.is_on_track, session);
    let car_id = car.map(|car| car.car_id);
    let car_class = car.and_then(|car| {
        mt_sim_iracing::car_badges::badge_for_car(car.car_id).or_else(|| {
            (!car.car_class_short_name.is_empty()).then_some(car.car_class_short_name.as_str())
        })
    });
    let cars = snapshot
        .into_iter()
        .flat_map(|snapshot| &snapshot.cars)
        .filter(|car| !car.is_pace_car)
        .map(|car| {
            (
                car.car_id,
                car.car_screen_name.as_str(),
                car.car_class_short_name.as_str(),
            )
        });
    out.send_if_modified(|previous| {
        let mut current = cars.clone();
        if previous.as_ref().is_some_and(|previous| {
            previous.situation.context == context
                && previous.situation.car_id == car_id
                && previous.situation.car_class.as_deref() == car_class
                && previous.cars.iter().all(|car| {
                    current.next().is_some_and(|(id, name, badge)| {
                        car.car_id == id && car.name == name && car.badge == badge
                    })
                })
                && current.next().is_none()
        }) {
            return false;
        }
        *previous = Some(SwitchObservation {
            situation: SwitchSituation::new(context, car_id, car_class),
            cars: cars
                .map(|(car_id, name, badge)| SwitchCar {
                    car_id,
                    name: name.into(),
                    badge: badge.into(),
                    retired: false,
                })
                .collect(),
        });
        true
    });
}

fn publish_status(status: &watch::Sender<ConnectionStatus>, next: ConnectionStatus) {
    status.send_if_modified(|previous| {
        if *previous == next {
            return false;
        }

        *previous = next;
        true
    });
}

#[test]
fn connection_state_is_published_only_on_transitions() {
    let (writer, mut reader) = watch::channel(ConnectionStatus::Idle);
    publish_status(&writer, ConnectionStatus::Idle);
    assert!(!reader.has_changed().unwrap());

    publish_status(&writer, ConnectionStatus::Waiting);
    assert!(reader.has_changed().unwrap());
    assert_eq!(*reader.borrow_and_update(), ConnectionStatus::Waiting);

    publish_status(&writer, ConnectionStatus::Connected);
    assert!(reader.has_changed().unwrap());
    assert_eq!(*reader.borrow_and_update(), ConnectionStatus::Connected);

    publish_status(&writer, ConnectionStatus::Connected);
    assert!(!reader.has_changed().unwrap());

    publish_status(&writer, ConnectionStatus::Waiting);
    assert!(reader.has_changed().unwrap());
    assert_eq!(*reader.borrow_and_update(), ConnectionStatus::Waiting);

    publish_status(&writer, ConnectionStatus::Idle);
    assert!(reader.has_changed().unwrap());
    assert_eq!(*reader.borrow_and_update(), ConnectionStatus::Idle);
}
