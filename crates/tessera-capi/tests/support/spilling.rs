//! Another participant of a table that several processes build, for a test
//! that needs the table split or a partition on disk: the machine of a
//! build over the words of the table's spill, stepped as the node of that
//! process steps it.

use tessera_capi::c::{
    Code, SHARED_ATTACH, SHARED_ATTACHED, SHARED_BATCH, SHARED_BUILD, SHARED_DONE, SHARED_NOTHING,
    SHARED_PLANNED, SHARED_SEND, SHARED_SENT, SHARED_SPLIT, SHARED_SWITCH, SharedBuildAction,
    SharedBuildEvent, SharedBuildHost, SharedBuildParams, Status, tess_shared_build_init,
    tess_shared_build_step, tess_table_spill_add_bytes,
};

/// The participant, told that its batch passed the budget, splits the
/// table of `spill`, whole so far and with no byte counted, into
/// `partitions`, and takes its own level of them.
pub fn split(spill: &mut [u64], partitions: u32) {
    let mut other = Participant::building(spill, 1.0);
    let over = event(SHARED_BATCH, 1);
    assert_eq!(other.step(spill, &[], over), (SHARED_SPLIT, 0));
    let planned = SharedBuildEvent {
        value: partitions,
        ..event(SHARED_PLANNED, 0)
    };
    assert_eq!(
        other.step(spill, &[], planned),
        (SHARED_SWITCH, partitions),
        "the partitions in force"
    );
    let resident = vec![1; partitions as usize];
    assert_eq!(
        other.step(spill, &resident, event(SHARED_DONE, 0)),
        (SHARED_NOTHING, 0)
    );
}

/// The participant sends `partition` of the `partitions` in force to disk,
/// where no partition holds bytes and none is on disk: it counts a byte of
/// its own there, and takes it away once the partition is sent.
pub fn send(spill: &mut [u64], partitions: u32, partition: u32) {
    let over = add(spill, partition, 1);
    // With a start of 0 any byte in memory passes the limit.
    let mut other = Participant::building(spill, 0.0);
    let batch = event(SHARED_BATCH, u32::from(over));
    assert_eq!(other.step(spill, &[], batch), (SHARED_SWITCH, partitions));
    let mut resident = vec![1; partitions as usize];
    assert_eq!(
        other.step(spill, &resident, event(SHARED_DONE, 0)),
        (SHARED_SEND, partition)
    );
    add(spill, partition, -1);
    resident[partition as usize] = 0;
    assert_eq!(
        other.step(spill, &resident, event(SHARED_SENT, 1)),
        (SHARED_NOTHING, 0)
    );
}

/// Count bytes of a partition; whether the table's pass the budget.
fn add(spill: &mut [u64], partition: u32, bytes: i64) -> bool {
    let mut status = Status::new();
    let mut over = false;
    // SAFETY: the words of the slice, and a local output and status.
    let code = unsafe {
        tess_table_spill_add_bytes(
            spill.as_mut_ptr(),
            spill.len(),
            true,
            bytes,
            partition as i32,
            &raw mut over,
            &raw mut status,
        )
    };
    assert_eq!(code, Code::Ok, "{}", status.message());
    over
}

fn event(kind: u32, flag: u32) -> SharedBuildEvent {
    SharedBuildEvent {
        kind,
        flag,
        ..SharedBuildEvent::default()
    }
}

/// A participant with counters of its own, which a split does not read.
struct Participant {
    machine: [u64; 14],
    counters: [u64; 4],
}

impl Participant {
    /// One that attached as the build began, which sends one partition a
    /// batch while the memory passes `start` of the budget.
    fn building(spill: &mut [u64], start: f64) -> Self {
        let params = SharedBuildParams {
            start,
            target: 1.0,
            spilled: 1.0,
            limit: 1,
            max_chunks: 1,
            per_check: 1,
            preserve: 0,
        };
        let mut other = Self {
            machine: [0; 14],
            counters: [0; 4],
        };
        let mut status = Status::new();
        // SAFETY: a local machine, parameters and status.
        let code = unsafe {
            tess_shared_build_init(
                other.machine.as_mut_ptr().cast(),
                &raw const params,
                &raw mut status,
            )
        };
        assert_eq!(code, Code::Ok, "{}", status.message());
        let done = event(SHARED_DONE, 0);
        assert_eq!(other.step(spill, &[], done), (SHARED_ATTACH, 0));
        // The barrier answers with the first phase, 0.
        let attached = event(SHARED_ATTACHED, 0);
        assert_eq!(other.step(spill, &[], attached), (SHARED_BUILD, 0));
        other
    }

    /// The kind and the partition of the next action.
    fn step(&mut self, spill: &mut [u64], resident: &[u8], event: SharedBuildEvent) -> (u32, u32) {
        let host = SharedBuildHost {
            counters: self.counters.as_mut_ptr(),
            spill: spill.as_mut_ptr(),
            nspill: spill.len(),
            resident: resident.as_ptr(),
            nresident: resident.len(),
        };
        // No action's kind, which the step must write over.
        let mut action = SharedBuildAction {
            kind: u32::MAX,
            ..SharedBuildAction::default()
        };
        let mut status = Status::new();
        // SAFETY: a local machine, regions of the lengths the host names,
        // and a local event, action and status.
        let code = unsafe {
            tess_shared_build_step(
                self.machine.as_mut_ptr().cast(),
                &raw const host,
                &raw const event,
                &raw mut action,
                &raw mut status,
            )
        };
        assert_eq!(code, Code::Ok, "{}", status.message());
        (action.kind, action.partition)
    }
}
