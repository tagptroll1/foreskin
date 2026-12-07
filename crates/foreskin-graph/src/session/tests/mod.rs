//! Ports of `ForemanTest/Graph/{ProductionGraphSession*,GraphAutoconnect,
//! NodeViewModelDiagnostics}Tests.cs` and the UI independent tests of
//! `ProductionGraphViewerEditTests.cs`.
//!
//! Not ported: `Detach` (there is nothing to detach; views are taken on demand) and the viewer
//! tests about panels, choosers and mouse selection.

mod autoconnect;
mod commands;
mod flowchart;
mod session;

use std::sync::Arc;

use super::{NodeView, Session};
use crate::nodes::{NodeId, Point};
use crate::test_util::{TestContext, simple_chain};

const ORIGIN: Point = Point::new(0, 0);

/// A session over an empty graph and the data of `ctx`. Create items and recipes first.
fn session(ctx: TestContext) -> Session {
    let graph = ctx.graph();
    Session::new(graph, Arc::new(ctx.data))
}

/// `GraphSessionTestHelper.BuildSimpleChain` with a session over it.
fn chain() -> Session {
    let (builder, _) = simple_chain();
    let built = builder.build();
    Session::new(built.graph, Arc::new(built.ctx.data))
}

fn view(session: &Session, id: NodeId) -> NodeView {
    session.node_view(id, false).expect("node view")
}
