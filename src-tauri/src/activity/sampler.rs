//! Measures between two moments, and remembers names in the meantime.

use std::{
    cmp::Reverse,
    collections::HashMap,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use super::{
    programs::{self, Before, Program},
    ActivityView, ProgramView,
};
use crate::{
    applications::{AppIdentity, LaunchTarget},
    platform::{
        drives,
        load::{self, Counters},
        metrics,
        processes::{self, Names, ProcessId, Processes},
    },
};

/// Long enough between the first two readings to say something.
const FIRST: Duration = Duration::from_millis(350);
/// Names come from the shell, which is slow. The list does not wait for all of
/// them; the rest follow with the next reading.
const NAMING: Duration = Duration::from_millis(120);

pub struct Sampler {
    processes: Processes,
    names: Names,
    /// By the key of each program.
    known: HashMap<String, AppIdentity>,
    endable: HashMap<ProcessId, bool>,
    counters: Option<Counters>,
    metrics: metrics::Sampler,
    at: Instant,
    before: HashMap<ProcessId, Before>,
    network: Option<(u64, u64)>,
    programs: Vec<Program>,
}

impl Sampler {
    pub fn start() -> Self {
        let mut sampler = Self {
            processes: Processes::default(),
            names: Names::default(),
            known: HashMap::new(),
            endable: HashMap::new(),
            counters: Counters::open(),
            metrics: metrics::Sampler::start(),
            at: Instant::now(),
            before: HashMap::new(),
            network: load::network(),
            programs: Vec::new(),
        };
        sampler.measure();
        thread::sleep(FIRST);
        sampler
    }

    fn measure(&mut self) -> Duration {
        let now = Instant::now();
        let passed = now - std::mem::replace(&mut self.at, now);
        let list = self.processes.list();
        let processors = thread::available_parallelism().map_or(1, usize::from);
        let ours = std::process::id();
        self.programs = programs::group(&list, &self.before, passed, processors, ours);
        // The busiest and largest are named first, as they are what is seen first.
        self.programs
            .sort_by_key(|program| Reverse(((program.cpu * 10.0) as u32, program.memory)));
        let used = |process: &processes::Process| Before {
            cpu: process.cpu,
            transferred: process.transferred,
        };
        self.before = list.iter().map(|p| (p.id, used(p))).collect();
        self.endable.retain(|id, _| self.before.contains_key(id));
        passed
    }

    pub fn read(&mut self) -> ActivityView {
        let passed = self.measure().as_secs_f64().max(0.001);
        self.name_some();
        let load = self.counters.as_ref().map(Counters::read);
        let load = load.unwrap_or_default();
        let network = load::network();
        let rate = |now: u64, before: u64| (now.saturating_sub(before) as f64 / passed) as u64;
        let (received, sent) = match (self.network, network) {
            (Some(before), Some(now)) => (Some(rate(now.0, before.0)), Some(rate(now.1, before.1))),
            _ => (None, None),
        };
        self.network = network;
        let metrics = self.metrics.sample();
        ActivityView {
            processor: metrics.map_or(0, |metrics| metrics.cpu),
            memory_used: metrics.map_or(0, |metrics| metrics.memory_used),
            memory_total: metrics.map_or(0, |metrics| metrics.memory_total),
            disk: load.disk,
            received,
            sent,
            graphics: load.graphics,
            graphics_heat: load.graphics_heat,
            neural: load.neural,
            programs: self.view(),
            drives: drives::letters(),
        }
    }

    fn name_some(&mut self) {
        let until = Instant::now() + NAMING;
        for program in &self.programs {
            if self.known.contains_key(&program.key) {
                continue;
            }
            if Instant::now() >= until {
                break;
            }
            let first = program.processes[0];
            if let Some(app) = self.names.of(first, &program.image) {
                self.known.insert(program.key.clone(), app);
            }
        }
    }

    fn view(&mut self) -> Vec<ProgramView> {
        let (programs, endable) = (&self.programs, &mut self.endable);
        let view = |program: &Program| {
            let app = self.known.get(&program.key);
            let name = app.map_or_else(
                || programs::plain_name(&program.image),
                |app| app.name.as_str(),
            );
            ProgramView {
                id: program.key.clone(),
                name: name.to_owned(),
                icon: app.filter(|app| has_icon(app)).map(|app| app.id.clone()),
                processes: program.processes.len(),
                processor: program.cpu,
                memory: program.memory,
                transferred: program.transferred,
                can_end: can_end(program, endable),
            }
        };
        programs.iter().map(view).collect()
    }

    pub fn identity(&self, id: &str) -> Option<&AppIdentity> {
        self.known.values().find(|app| app.id == id)
    }

    /// The processes to end, if that is possible at all.
    pub fn may_end(&mut self, key: &str) -> Option<Vec<ProcessId>> {
        let program = self.programs.iter().find(|program| program.key == key)?;
        can_end(program, &mut self.endable).then(|| program.processes.clone())
    }
}

/// Nothing is to be read from a file that is only known by its name.
fn has_icon(app: &AppIdentity) -> bool {
    match &app.target {
        LaunchTarget::Executable(path) => Path::new(path).is_absolute(),
        LaunchTarget::AppUserModelId(_) => true,
    }
}

/// Only if it would work for all of it.
fn can_end(program: &Program, known: &mut HashMap<ProcessId, bool>) -> bool {
    let ours = std::process::id();
    !programs::is_critical(&program.key)
        && program.processes.iter().all(|&id| {
            id.number != ours && *known.entry(id).or_insert_with(|| processes::may_end(id))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_this_computer() {
        let start = Instant::now();
        let mut sampler = Sampler::start();
        println!("started in {:?}", start.elapsed());
        for _ in 0..4 {
            let start = Instant::now();
            let view = sampler.read();
            let named = sampler.known.len();
            println!(
                "{:?}: {}% {:?} {:?} {:?}, {named} of {} named",
                start.elapsed(),
                view.processor,
                view.disk,
                view.received,
                view.graphics,
                view.programs.len()
            );
            assert!(view.memory_used < view.memory_total);
            thread::sleep(Duration::from_millis(200));
        }
        let view = sampler.view();
        for program in view.iter().take(12) {
            println!(
                "{} {:.1}% {} MB end: {}",
                program.name,
                program.processor,
                program.memory >> 20,
                program.can_end
            );
        }
        let image = std::env::current_exe().unwrap();
        let key = image.file_name().unwrap().to_string_lossy().to_lowercase();
        let ours = view.iter().find(|program| program.id == key).unwrap();
        // It never offers to end itself.
        assert!(!ours.can_end && ours.memory > 0);
        assert!(sampler.may_end(&key).is_none());
        let system = view.iter().find(|program| program.id == "csrss.exe");
        assert!(!system.unwrap().can_end);
    }
}
