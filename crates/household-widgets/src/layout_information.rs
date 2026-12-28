// SPDX-License-Identifier: GPL-3.0-only

//! Pure source facts in a plan, exposed only by native accepted-box traversal.
use super::*;
use std::any::Any;

/// Application-owned stable identity of one source instance.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SourceId(pub u64);

/// Family-local logical information identity, independent of widget shape.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct InformationId(pub &'static str);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LossKind {
    Shortened,
    Omitted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InformationLoss {
    pub identity: InformationId,
    pub kind: LossKind,
}

/// Facts about this prepared snapshot's selected form. This is presentation
/// loss, not a generic status, pending-value or preview classification. An empty
/// losses vector explicitly means this source has no reported information loss.
#[derive(Clone, Debug)]
pub struct SourceReport {
    pub source: SourceId,
    pub revision: u64,
    pub presentation: Option<Presentation>,
    pub level: Level,
    pub size: Size,
    pub losses: Vec<InformationLoss>,
    pub(super) owner: PreparedId,
}

impl PartialEq for SourceReport {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
            && self.revision == other.revision
            && self.presentation == other.presentation
            && self.level == other.level
            && self.size == other.size
            && self.losses == other.losses
    }
}

/// Published by `Operation::custom` with the box its part's plan gives it,
/// by the placing widget that holds the part, and only by a rendering that
/// is operated on (`Faults::operated_on`). Consumers must collect afresh
/// after accepted layout and match the source revision before choosing
/// recovery contents. A missing source has no report.
#[derive(Clone, Debug, PartialEq)]
pub struct AcceptedSourceReport {
    pub report: SourceReport,
    pub bounds: Rectangle,
}

/// A fresh collector represents one traversal of the current native tree.
/// Trial queries cannot modify it or publish facts into an application registry.
#[derive(Default)]
pub struct SourceReports {
    reports: Vec<AcceptedSourceReport>,
}

impl SourceReports {
    pub fn reports(&self) -> &[AcceptedSourceReport] {
        &self.reports
    }

    pub fn into_reports(self) -> Vec<AcceptedSourceReport> {
        self.reports
    }
}

impl Operation for SourceReports {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(
        &mut self,
        _: Option<&cosmic::iced::advanced::widget::Id>,
        _: Rectangle,
        state: &mut dyn Any,
    ) {
        if let Some(report) = state.downcast_ref::<AcceptedSourceReport>() {
            self.reports.push(report.clone());
        }
    }
}

pub(super) type InformationQuery<'a> =
    Rc<dyn Fn(Level, &GeometryPlan) -> Vec<InformationLoss> + 'a>;

#[derive(Clone)]
pub(super) struct SourceInformation<'a> {
    pub source: SourceId,
    pub revision: u64,
    pub report: InformationQuery<'a>,
}
