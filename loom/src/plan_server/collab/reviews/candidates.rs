use anyhow::{ensure, Context, Result};

use super::require;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::Action;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::reviews::ReviewCandidate;

pub fn candidates(
    ctx: &PlanContext,
    person: &Person,
    feature: &str,
    query: &str,
) -> Result<Vec<ReviewCandidate>> {
    require(ctx, person, feature, Action::RequestReview)?;
    ensure!(
        query.chars().count() <= 256,
        "The reviewer search is too long."
    );
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let access = ctx.access();
    Ok(people::suggest(&store, query.trim(), 50)?
        .iter()
        .filter_map(|person| {
            let role = access.role_of_id(&person.id, feature)?;
            Some(ReviewCandidate {
                person: person.into(),
                role,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests;
