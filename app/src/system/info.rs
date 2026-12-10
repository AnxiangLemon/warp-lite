use std::ffi::OsStr;

use sysinfo::{ProcessesToUpdate, System};
use warpui::{Entity, SingletonEntity};

pub struct SystemInfo {
    system: System,
}

impl SystemInfo {
    pub fn new() -> Self {
        Self {
            system: System::new(),
        }
    }

    pub fn refresh_process_names(&mut self) {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );
    }

    pub fn processes_by_name<'a>(
        &'a self,
        name: &'a str,
    ) -> impl Iterator<Item = &'a sysinfo::Process> {
        self.system.processes_by_name(OsStr::new(name))
    }
}

impl Entity for SystemInfo {
    type Event = ();
}

impl SingletonEntity for SystemInfo {}
