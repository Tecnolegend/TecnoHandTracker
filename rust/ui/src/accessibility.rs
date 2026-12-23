//! Makes egui's accessibility tree usable for TalkBack.

use std::collections::HashMap;

use egui::accesskit::{Node, NodeId, Rect};

/// egui leaves its root and its layout containers without a size. Android
/// treats that as invisible and hides every control inside from TalkBack, so
/// containers get the bounds of their contents and the root gets the window.
#[derive(Default)]
pub struct SizedNodes;

impl egui::Plugin for SizedNodes {
    fn debug_name(&self) -> &'static str {
        "sized-nodes"
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        let Some(update) = &mut output.platform_output.accesskit_update else {
            return;
        };
        let window = ctx.viewport_rect();
        let window = Rect {
            x0: window.min.x.into(),
            y0: window.min.y.into(),
            x1: window.max.x.into(),
            y1: window.max.y.into(),
        };
        let root = update.tree.as_ref().map(|tree| tree.root);
        let index: HashMap<NodeId, usize> = update
            .nodes
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, i))
            .collect();
        let missing: Vec<usize> = (0..update.nodes.len())
            .filter(|&i| update.nodes[i].1.bounds().is_none())
            .collect();
        for i in missing {
            let bounds = if Some(update.nodes[i].0) == root {
                window
            } else {
                contents(&update.nodes, &index, i, 0).unwrap_or(window)
            };
            update.nodes[i].1.set_bounds(bounds);
        }
    }
}

fn contents(
    nodes: &[(NodeId, Node)],
    index: &HashMap<NodeId, usize>,
    node: usize,
    depth: usize,
) -> Option<Rect> {
    if depth > 64 {
        return None;
    }
    nodes[node]
        .1
        .children()
        .iter()
        .filter_map(|id| {
            let child = *index.get(id)?;
            let own = nodes[child].1.bounds();
            own.or_else(|| contents(nodes, index, child, depth + 1))
        })
        .reduce(|a, b| a.union(b))
}
