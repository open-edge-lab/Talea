//! Guasti voluti, solo per le prove: Talea che si chiude di colpo, un comando che non riesce, qualcuno che scrive
//! proprio in quel momento. Nel prodotto non esistono.

use std::future::poll_fn;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use std::time::Duration;

use crate::error::GitError;

#[cfg(not(debug_assertions))]
compile_error!("the faults are only for the tests");

tokio::task_local! {
    static FAULTS: Faults;
}

/// Che cosa sta per succedere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Un comando che legge.
    Reading,
    /// Un comando che modifica il repository.
    Changing,
    /// Un file che scrive o toglie Talea.
    Writing,
}

/// Che cosa va storto.
pub enum Fault {
    /// Talea si chiude, e non fa più nulla. Ciò che stava per succedere non succede.
    Close,
    /// Il comando non parte, o il file non si può scrivere.
    Fail,
    /// Il comando ci mette troppo, e si rinuncia ad aspettarlo.
    TakeTooLong,
    /// Il comando finisce, ma Talea non lo viene a sapere.
    LoseAnswer,
    /// Un attimo prima succede altro.
    Meanwhile(Box<dyn FnOnce() + Send>),
}

/// Un guasto a un passo preciso. Senza guasto conta soltanto i passi.
#[derive(Clone, Default)]
pub struct Faults(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    reached: Vec<(Step, &'static str)>,
    planned: Option<Planned>,
    is_closed: bool,
}

struct Planned {
    step: Step,
    /// Quanti altri passi come questo aspettare.
    after: usize,
    fault: Fault,
}

/// Come finisce chi chiede a Talea qualcosa mentre si chiude.
struct Closed;

impl Faults {
    pub fn at(step: Step, after: usize, fault: Fault) -> Self {
        let planned = Some(Planned { step, after, fault });
        Self(Arc::new(Mutex::new(State {
            planned,
            ..State::default()
        })))
    }

    /// Esegue un lavoro. Niente se nel frattempo Talea si è chiusa.
    pub async fn during<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let mut work = pin!(FAULTS.scope(self.clone(), work));
        poll_fn(|context| {
            let polled = catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(context)));
            match polled {
                // Se il lavoro era in un altro task, chi lo aspettava ha saputo solo che si è interrotto.
                Ok(polled) => polled.map(|done| (!self.lock().is_closed).then_some(done)),
                Err(end) if end.is::<Closed>() => Poll::Ready(None),
                Err(panic) => resume_unwind(panic),
            }
        })
        .await
    }

    /// Passi arrivati fin qui, con il nome del comando.
    pub fn reached(&self, step: Step) -> Vec<&'static str> {
        let state = self.lock();
        let same = state.reached.iter().filter(|(known, _)| *known == step);
        same.map(|(_, name)| *name).collect()
    }

    /// Vero se il guasto c'è già stato.
    pub fn has_happened(&self) -> bool {
        self.lock().planned.is_none()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next(&self, step: Step, name: &'static str) -> Option<Fault> {
        let mut state = self.lock();
        state.reached.push((step, name));
        let planned = state.planned.as_mut().filter(|it| it.step == step)?;
        if let Some(left) = planned.after.checked_sub(1) {
            planned.after = left;
            return None;
        }
        let fault = state.planned.take()?.fault;
        state.is_closed = matches!(fault, Fault::Close);
        Some(fault)
    }
}

/// Lo stesso lavoro, da eseguire in un altro task: ciò che deve andare storto lo segue.
pub fn carried<T>(work: impl Future<Output = T>) -> impl Future<Output = T> {
    let faults = FAULTS.try_with(Clone::clone).unwrap_or_default();
    FAULTS.scope(faults, work)
}

/// Da chiamare prima di avviare un comando. Vero se poi non se ne saprà nulla.
pub(crate) fn before_command(step: Step, name: &'static str) -> io::Result<bool> {
    let fault = FAULTS.try_with(|faults| faults.next(step, name));
    match fault.ok().flatten() {
        None => Ok(false),
        Some(Fault::Close) => resume_unwind(Box::new(Closed)),
        Some(Fault::Fail) => Err(io::ErrorKind::StorageFull.into()),
        Some(Fault::TakeTooLong) => Err(io::ErrorKind::TimedOut.into()),
        Some(Fault::LoseAnswer) => Ok(true),
        Some(Fault::Meanwhile(action)) => {
            action();
            Ok(false)
        }
    }
}

/// Come racconta un guasto chi doveva avviare un comando.
pub(crate) fn failure_of(command: &str, error: io::Error) -> GitError {
    if error.kind() == io::ErrorKind::TimedOut {
        GitError::TimedOut {
            command: command.to_owned(),
            limit: Duration::ZERO,
        }
    } else {
        GitError::Start(error)
    }
}

/// Da chiamare prima di scrivere o togliere un file.
pub fn before_writing() -> io::Result<()> {
    before_command(Step::Writing, "file").map(drop)
}
