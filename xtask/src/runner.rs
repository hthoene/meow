//! Runs external commands and reports them.

use std::{borrow::Cow, path::Path, process::Command, thread, time::Instant};

use crate::error::Error;

/// One command of a check.
pub(crate) struct Step {
    name: &'static str,
    program: &'static str,
    args: Vec<Cow<'static, str>>,
    env: Option<(&'static str, Cow<'static, str>)>,
}

impl Step {
    pub(crate) fn new(name: &'static str, command: &'static str) -> Self {
        let mut words = command.split_whitespace();
        Self {
            name,
            program: words.next().unwrap_or_default(),
            args: words.map(Cow::from).collect(),
            env: None,
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    /// Adds an argument that is only known at run time or contains spaces.
    pub(crate) fn arg(mut self, arg: impl Into<Cow<'static, str>>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub(crate) fn env(mut self, key: &'static str, value: impl Into<Cow<'static, str>>) -> Self {
        self.env = Some((key, value.into()));
        self
    }

    pub(crate) fn run(&self, root: &Path) -> Result<String, Error> {
        let args: Vec<&str> = self.args.iter().map(AsRef::as_ref).collect();
        let env = self.env.as_ref().map(|(key, value)| (*key, value.as_ref()));
        run_with(root, self.program, &args, env)
    }
}

/// Runs a program and returns what it prints.
pub(crate) fn run(folder: &Path, program: &str, args: &[&str]) -> Result<String, Error> {
    run_with(folder, program, args, None)
}

pub(crate) fn run_with(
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
