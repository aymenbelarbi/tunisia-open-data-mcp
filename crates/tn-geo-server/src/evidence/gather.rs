//! Carrying out a plan: what is read, how much at most, and what happens when a publisher does
//! not answer.
//!
//! The cost is known before the first request, because the planner never plans more than may be
//! read. A source that fails is taken out and the question is planned again, so the one that
//! replaces it is chosen by the same rules as the first. What was read before is not read again.

use std::time::Duration;

use futures::future::join_all;
use tn_geo::containing::{self, Containing};
use tn_geo::divisions::{self, Division, Level};
use tn_geo::period::Period;
use tn_geo::route::{self, Access, Gate, MAX_CELLS, Offer, Plan, Role, Step};
use tn_mcp_common::{ToolErrorKind, ToolFailure};

use super::question::{Asked, Where};
use super::reading::{Reading, delegation_at};
use crate::features::{self, InLayer};
use crate::grids::{self, Cells};
use crate::offers::offers;

/// How long one source may take. Three rounds of it stay under the four minutes after which a
/// client gives up on a call.
const WAIT_FOR_A_SOURCE: Duration = Duration::from_secs(60);

/// How many times a question is planned again because a source did not answer.
const MOST_ROUNDS: usize = 3;

/// Where the publishers' data comes from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stores<'a> {
    pub features: &'a features::store::Store,
    pub grids: &'a grids::store::Store,
}

/// What a step gave.
#[derive(Debug)]
pub(super) enum Got {
    /// The values of one number of a grid.
    Cells(Cells),
    /// The places and zones of one layer.
    Features(InLayer),
    /// Units of the census table.
    Units(Vec<&'static Division>),
    /// What outlines hold a point.
    Containing(Containing),
    /// Nothing, because it has to be read at a point.
    NeedsPoint,
}

/// A source that did not answer.
#[derive(Debug)]
pub(super) struct Failed {
    pub offer: &'static Offer,
    /// What it was to be in the answer.
    pub role: Role,
    pub failure: ToolFailure,
}

/// What was read for a question.
#[derive(Debug)]
pub(super) struct Gathered {
    /// The plan that was carried out in the end.
    pub plan: Plan<'static>,
    /// What each of its steps gave, in its order. `None` for a step that replaces a source that
    /// failed, when nothing was left to read it with.
    pub got: Vec<Option<Got>>,
    pub failed: Vec<Failed>,
    /// The layers and cells that were looked at, those of sources that failed included.
    pub reads: u32,
}

/// What makes two steps one read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    id: String,
    measure: Option<String>,
    indicator: String,
    times: Option<(Period, Period)>,
}

impl Key {
    fn of(step: &Step<'_>) -> Self {
        Self {
            id: step.offer.id().to_owned(),
            measure: step.offer.measure.clone(),
            indicator: step.offer.indicator.clone(),
            times: step.times.map(|times| (times.first, times.last)),
        }
    }
}

/// Read what answers `asked`.
///
/// # Errors
///
/// Before any request: an `invalid_arguments` failure when the source has to be read at a point
/// and the question gives none, and a `budget_exceeded` one when every source needs more reads
/// than are allowed. A publisher that does not answer is no error: it is in
/// [`Gathered::failed`].
pub(super) async fn gather(stores: Stores<'_>, asked: &Asked) -> Result<Gathered, ToolFailure> {
    let mut failed: Vec<Failed> = Vec::new();
    let mut read: Vec<(Key, Got)> = Vec::new();
    let (mut spent, mut spent_cells, mut looked_at) = (0, 0, 0);
    for round in 1.. {
        let left = offers().iter().filter(|offer| {
            !failed
                .iter()
                .any(|failed| std::ptr::eq::<Offer>(failed.offer, *offer))
        });
        let plan = route::plan(left, &asked.request);
        if round == 1 {
            refuse(&plan, asked)?;
        }
        let mut to_read = Vec::new();
        for step in &plan.steps {
            if read.iter().any(|(key, _)| *key == Key::of(step)) {
                continue;
            }
            let cells = if step.offer.access == Access::Grid {
                step.reads
            } else {
                0
            };
            if spent + step.reads > asked.request.max_reads || spent_cells + cells > MAX_CELLS {
                continue;
            }
            spent += step.reads;
            spent_cells += cells;
            to_read.push(step);
        }
        let answers = join_all(to_read.iter().map(|step| one(stores, step, asked))).await;
        let mut another_round = false;
        for (step, answer) in to_read.into_iter().zip(answers) {
            match answer {
                Ok((got, reads)) => {
                    looked_at += reads;
                    read.push((Key::of(step), got));
                }
                // A question that this program got wrong is not the publisher's silence.
                Err(failure)
                    if matches!(
                        failure.kind(),
                        ToolErrorKind::InvalidArguments | ToolErrorKind::Internal
                    ) =>
                {
                    return Err(failure);
                }
                Err(failure) => {
                    looked_at += step.reads;
                    another_round = true;
                    failed.push(Failed {
                        offer: step.offer,
                        role: step.role,
                        failure,
                    });
                }
            }
        }
        if !another_round || round == MOST_ROUNDS {
            let got = plan
                .steps
                .iter()
                .map(|step| {
                    let at = read.iter().position(|(key, _)| *key == Key::of(step))?;
                    Some(read.swap_remove(at).1)
                })
                .collect();
            return Ok(Gathered {
                plan,
                got,
                failed,
                reads: looked_at,
            });
        }
    }
    Err(ToolFailure::internal("a plan without an end"))
}

/// Refuse a question that cannot be answered, before anything is asked of a publisher.
fn refuse(plan: &Plan<'_>, asked: &Asked) -> Result<(), ToolFailure> {
    if let Some(primary) = plan.primary() {
        return if primary.needs_point {
            Err(ToolFailure::invalid_arguments(format!(
                "`{}` is read at a place, and the question names none",
                asked.indicator.id
            ))
            .suggesting(
                "Give `latitude` and `longitude`, or a governorate or a delegation in `within`.",
            ))
        } else {
            Ok(())
        };
    }
    let too_dear: Vec<String> = plan
        .refused
        .iter()
        .filter(|refusal| refusal.gate == Gate::Cost)
        .map(|refusal| format!("`{}`: {}", refusal.offer.id(), refusal.reason))
        .collect();
    if too_dear.is_empty() {
        return Ok(());
    }
    Err(ToolFailure::new(
        ToolErrorKind::BudgetExceeded,
        format!(
            "this takes more reads than `max_reads` allows, and nothing was read. {}",
            too_dear.join(" ")
        ),
    )
    .suggesting(format!(
        "Raise `max_reads`, which can be up to {}, or ask for fewer months.",
        route::MAX_READS
    )))
}

/// Read one step, and say how many layers or cells that took.
async fn one(
    stores: Stores<'_>,
    step: &Step<'_>,
    asked: &Asked,
) -> Result<(Got, u32), ToolFailure> {
    let asking = async {
        Ok(match Reading::of(step, asked)? {
            Reading::Units(_) => (Got::Units(units(asked)), 0),
            Reading::Containing(args) => {
                let at = crate::point::in_tunisia(args.latitude, args.longitude)?;
                let areas = containing::areas().ok_or_else(|| {
                    ToolFailure::internal("the recorded outlines could not be read")
                })?;
                (Got::Containing(areas.containing(at)), 0)
            }
            Reading::Features(layer, args) => {
                let found = features::in_layer(stores.features, layer, &args).await?;
                (Got::Features(found), step.reads)
            }
            Reading::Cells {
                layer,
                measure,
                maps,
                at,
                ..
            } => {
                let cells = grids::cells(stores.grids, (&layer, &measure), at, maps).await?;
                let reads = u32::try_from(cells.reads).unwrap_or(step.reads);
                (Got::Cells(cells), reads.min(step.reads))
            }
            Reading::NeedsPoint => (Got::NeedsPoint, 0),
        })
    };
    tokio::time::timeout(WAIT_FOR_A_SOURCE, asking)
        .await
        .unwrap_or_else(|_| {
            Err(ToolFailure::new(
                ToolErrorKind::PortalUnavailable,
                format!("no answer within {} seconds", WAIT_FOR_A_SOURCE.as_secs()),
            ))
        })
}

/// The units of the census table that a question is about: the one it names, the delegation that
/// holds its point, or every governorate.
fn units(asked: &Asked) -> Vec<&'static Division> {
    match &asked.place {
        Where::Unit(unit) => vec![unit.division],
        Where::Point(at, _) => delegation_at(*at).into_iter().collect(),
        Where::Country => divisions::inside(None, Level::Governorate).collect(),
    }
}
