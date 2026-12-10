//! Hosted services and planner behavior that depends on sign-in.

use std::net::SocketAddr;
use std::sync::Arc;

use super::authoring::{Refusal, Take};
use super::context::{BindInfo, PlanContext};
use super::hosted::config::HostedConfig;
use super::hosted::identity::{IdentityGate, IdentityLeases, Person};
use super::hosted::membership::{creation, levels};
use super::ids::BrowserId;
use super::records::Records;
use super::wire::hosted::PersonView;
use super::wire::server::{HostedView, MissingPrereq, PrereqKind, ServerInfo};
use crate::web_server::interfaces::matching_addresses;

pub(crate) const RESTARTING: &str = "The planner is restarting";
pub(crate) const PRESSURE_RUNNING: &str = "A pressure run is in progress.";
pub(crate) const CLAUDE_UNAVAILABLE: &str =
    "Claude is not available on this planner. Contact your administrator.";

pub struct Hosted {
    pub config: Arc<HostedConfig>,
    pub records: Arc<Records>,
    pub gate: IdentityGate,
    pub leases: IdentityLeases,
}

impl BindInfo {
    pub(crate) fn new(local: SocketAddr, token: &str) -> Self {
        let urls = display_addrs(local)
            .iter()
            .map(|addr| format!("http://{addr}/?token={token}"))
            .collect();
        BindInfo {
            local,
            remote: !local.ip().is_loopback(),
            urls,
        }
    }

    pub(super) fn hosted(local: SocketAddr, config: &HostedConfig) -> Self {
        let urls = match &config.public_url {
            Some(url) => vec![url.to_string()],
            None => display_addrs(local)
                .into_iter()
                .map(|addr| format!("http://{addr}/"))
                .collect(),
        };
        Self {
            local,
            remote: !local.ip().is_loopback(),
            urls,
        }
    }
}

/// The addresses a browser reaches `local` at: `local` itself, or every interface address of
/// a wildcard bind.
pub(crate) fn display_addrs(local: SocketAddr) -> Vec<SocketAddr> {
    if !local.ip().is_unspecified() {
        return vec![local];
    }
    matching_addresses(local.ip())
        .into_iter()
        .map(|ip| SocketAddr::new(ip, local.port()))
        .collect()
}

impl Hosted {
    pub(super) fn fill_server_info(
        &self,
        ctx: &PlanContext,
        info: &mut ServerInfo,
        person: Option<&Person>,
        sign_out_url: Option<&str>,
    ) {
        let open = self.config.provider.is_none();
        info.hosted = Some(HostedView {
            open,
            sign_out_url: sign_out_url.map(str::to_owned),
            may_create: person.is_some_and(|p| creation::may_create(ctx, p)),
            needs_nickname: open && person.is_some_and(|p| p.display_name.is_empty()),
            level: person.and_then(|p| levels::level_of(ctx, p)),
            email_identifies: self.config.email_identifies(),
        });
        info.remote = false;
        info.you.person = person.map(PersonView::from);
        if let Some(person) = person {
            info.you.name = person.display_name.clone();
        }
        if !info.read_only.is_empty() {
            info.read_only = vec![MissingPrereq {
                what: PrereqKind::Claude,
                message: CLAUDE_UNAVAILABLE.to_owned(),
                fix: String::new(),
            }];
        }
    }
}

impl PlanContext {
    pub fn hosted(&self) -> Option<&Hosted> {
        self.hosted.get()
    }

    pub fn is_hosted(&self) -> bool {
        self.hosted().is_some()
    }

    pub fn acts_as_holder(&self, browser: &BrowserId) -> bool {
        self.is_hosted() || self.authoring().is_holder(browser)
    }

    pub fn refuse_if_stopping(&self) -> Result<(), &'static str> {
        if self.is_hosted() && self.is_stopping() {
            return Err(RESTARTING);
        }
        Ok(())
    }

    pub fn refuse_claude(&self) -> Result<(), &'static str> {
        self.refuse_if_stopping()?;
        if self.is_hosted() && self.read_only().is_read_only() {
            return Err(CLAUDE_UNAVAILABLE);
        }
        if !self.is_hosted() && super::pressure::run_active(self) {
            return Err(PRESSURE_RUNNING);
        }
        Ok(())
    }

    /// [`super::authoring::Authoring::require`] for `browser`, with its public id and the stopping flag.
    pub fn require_authoring(&self, browser: &BrowserId, take: Take) -> Result<(), Refusal> {
        if self.is_hosted() {
            return match take {
                Take::TakeIfFree => self.refuse_if_stopping().map_err(|_| Refusal::Stopping),
                Take::HolderOnly => Ok(()),
            };
        }
        let public_id = self.presence().public_id(browser);
        self.authoring()
            .require(browser, &public_id, take, self.is_stopping())
    }

    /// The text a refused browser is shown.
    pub fn refusal_message(&self, refusal: &Refusal) -> String {
        match refusal {
            Refusal::Stopping if self.is_hosted() => RESTARTING.to_owned(),
            Refusal::ReadOnlyMode if self.is_hosted() => CLAUDE_UNAVAILABLE.to_owned(),
            Refusal::NotHolder { .. } => {
                let holder = self.authoring().view(self.presence()).holder;
                match holder {
                    Some(holder) => format!("Another browser holds authoring ({})", holder.name),
                    None => "Another browser holds authoring".to_owned(),
                }
            }
            Refusal::NoHolder => "Nobody holds authoring".to_owned(),
            Refusal::ReadOnlyMode => "loom plan is in read-only mode".to_owned(),
            Refusal::Stopping => "loom plan is stopping".to_owned(),
        }
    }
}
