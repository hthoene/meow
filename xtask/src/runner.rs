//! Runs external commands and reports them.

use std::{path::Path, process::Command, thread, time::Instant};

use crate::error::Error;

/// One command of a check.
pub(crate) struct Step {
    name: &'static str,
    program: &'static str,
    args: Vec<&'static str>,
    env: Option<(&'static str, &'static str)>,
}

impl Step {
    pub(crate) fn new(name: &'static str, command: &'static str) -> Self {
        let mut words = command.split_whitespace();
        Self {
            name,
            program: words.next().unwrap_or_default(),
            args: words.collect(),
            env: None,
        }
    }

    pub(crate) fn env(mut self, key: &'static str, value: &'static str) -> Self {
        self.env = Some((key, value));
        self
    }

    pub(crate) fn run(&self, root: &Path) -> Result<String, Error> {
        run_with(root, self.program, &self.args, self.env)
    }
}

/// Runs a program and returns what it prints.
pub(crate) fn run(folder: &Path, program: &str, args: &[&str]) -> Result<String, Error> {
    run_with(folder, program, args, None)
}

fn run_with(
    folder: &Path,
    program: &str,
    args: &[&str],
    env: Option<(&str, &str)>,
) -> Result<String, Error> {
    // Windows installs npm as a batch file, which needs its extension to be found.
    let program = match program {
        "npm" if cfg!(windows) => "npm.cmd",
        program => program,
    };
    let mut command = Command::new(program);
    command.args(args).current_dir(folder).envs(env);
    let output = command.output().map_err(|source| Error::Start {
        program: program.to_owned(),
        source,
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        return Ok(stdout.into_owned());
    }
    Err(Error::Command {
        command: format!("{program} {}", args.join(" ")),
        output: format!("{stdout}{}", String::from_utf8_lossy(&output.stderr)),
    })
}

/// Runs the chains side by side and the steps of a chain one after the other. A failed step stops
/// nothing, so one run shows every problem.
pub(crate) fn run_chains(root: &Path, chains: &[Vec<Step>]) -> Vec<&'static str> {
    thread::scope(|scope| {
        let running: Vec<_> = chains
            .iter()
            .map(|chain| scope.spawn(|| run_chain(root, chain)))
            .collect();
        running
            .into_iter()
            .flat_map(|chain| chain.join().unwrap_or_else(|_| vec!["runner"]))
            .collect()
    })
}

fn run_chain(root: &Path, chain: &[Step]) -> Vec<&'static str> {
    let failed = |step: &&Step| !report(step.name, || step.run(root).map(drop));
    chain.iter().filter(failed).map(|step| step.name).collect()
}

/// Runs a check, prints its result with the time it took and returns whether it passed.
pub(crate) fn report(name: &str, check: impl FnOnce() -> Result<(), Error>) -> bool {
    let start = Instant::now();
    let result = check();
    let seconds = start.elapsed().as_secs_f32();
    match result {
        Ok(()) => println!("ok    {name} ({seconds:.1}s)"),
        Err(ref error) => println!("FAIL  {name} ({seconds:.1}s)\n{error}\n"),
    }
    result.is_ok()
}
