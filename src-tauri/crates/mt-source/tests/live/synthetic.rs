use mt_model::sim::live::*;
use std::time::Duration;

pub fn scenario() -> impl Iterator<Item = Update> {
    [(0, 100), (10, 110), (20, 110), (30, 50)]
        .into_iter()
        .map(|(received, simulation)| {
            let mut update = Update::stamp(Stamp {
                received: Duration::from_millis(received),
                simulation: Some(Duration::from_millis(simulation)),
            });
            update.speed = Change::Set(match received {
                20 => Reading::Missing,
                _ => Reading::Current(
                    MetresPerSecond::new(if received == 10 { 0. } else { 5. }).unwrap(),
                    Origin::Measured,
                ),
            });
            if received % 20 == 0 {
                update.fuel = Change::Set(Reading::Current(
                    Litres::new(if received == 0 { 12. } else { 11. }).unwrap(),
                    Origin::Estimated,
                ));
            }
            if received == 0 {
                update.throttle = Change::Unsupported;
            }
            update
        })
}
