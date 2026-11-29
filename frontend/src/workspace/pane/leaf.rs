//! Tab groups: a pane's own tab bar (with drag-to-reorder and drag-out) plus the active tab's
//! content, which doubles as an edge/center drop target while a tab is being dragged.

use dioxus::prelude::*;
use dioxus_icons::lucide::{PanelBottom, PanelLeft, PanelRight, PanelTop, Plus, X};
use plugin_api::ViewId;

use super::super::model::{Edge, Node, NodeId};
use super::super::WORKSPACE;
use super::{
	commit_drag, drop_zone, set_hint, set_over, zone_rect, DropHint, DropTarget, GapShift, TabDrag, DRAG,
	DRAG_THRESHOLD,
};
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::context_menu;
use crate::components::context_menu::{ContextMenu, ContextMenuContent, ContextMenuItem};
use crate::elements::{PRIMARY_SIDEBAR_TOGGLE, SECONDARY_SIDEBAR_TOGGLE};
use crate::views::{NEW_TAB_VIEW, SIDEBAR_SWAPPED};

/// A single tab group: its own tab bar plus the active tab's content below it. `merged` means an
/// ancestor split paints one continuous glass bar across this leaf's top, so this bar drops its own
/// background/blur/rounding and just holds the controls (see `.pane-band` in `pane.scss`).
/// `top_left`/`top_right` mark the bars at the content's top corners: each carries the toggle for
/// the sidebar on that side, and the sidebar-adjacent one offsets itself to clear the collapsed
/// header (see `.leaf-tabbar` in `pane.scss`).
#[component]
pub(super) fn LeafPane(id: NodeId, merged: bool, top_left: bool, top_right: bool) -> Element {
	let node = WORKSPACE.read().node(id).cloned();
	let Some(Node::Leaf { tabs, active, .. }) = node else {
		return rsx! {};
	};

	// The collapsed primary sidebar's header overflows the corner it docks against — left, or right
	// when swapped — so only that corner's bar steps aside for it.
	let inner_top = if SIDEBAR_SWAPPED() { top_right } else { top_left };

	let active_view = tabs.get(active).map(|t| t.view.clone());

	// A pending tab press: (index, start x, start y). Promoted to a drag once the pointer moves
	// past `DRAG_THRESHOLD`; `moved` then suppresses the click that would fire selection.
	let mut press = use_signal(|| None::<(usize, f64, f64)>);
	let mut moved = use_signal(|| false);
	// Size (px) of this pane's drop overlay, for classifying the pointer into a zone while dragging.
	let mut drop_size = use_signal(|| (0.0_f64, 0.0_f64));
	// Size (px) of a tab pill, for positioning the bar-insertion line.
	let mut tab_size = use_signal(|| (0.0_f64, 0.0_f64));
	// Mounted pill elements keyed by tab id, so we can scroll the active tab into view.
	let mut tab_els = use_signal(std::collections::HashMap::<u64, std::rc::Rc<MountedData>>::new);
	// Open state of the tab context menu, controlled so a left-click on a tab can dismiss it.
	let mut menu_open = use_signal(|| false);
	// The tab a right-click opened the context menu on: (index, its view). There's a single menu
	// instance (rendered outside the scroll-masked tablist so it isn't clipped); this says which tab
	// its actions apply to.
	let mut menu_target = use_signal(|| None::<(usize, ViewId)>);

	// Keep the active tab in view: scroll to it whenever it changes (a new tab is added, or a
	// partially-visible tab is clicked). Reads WORKSPACE and `tab_els` so it reruns when the active
	// tab changes or its pill (re)mounts — the latter covers a freshly added tab that isn't in the
	// map yet when `active` first points at it.
	use_effect(move || {
		let els = tab_els.read();
		let ws = WORKSPACE.read();
		let Some(Node::Leaf { tabs, active, .. }) = ws.node(id) else {
			return;
		};
		let Some(el) = tabs.get(*active).and_then(|t| els.get(&t.id.0)).cloned() else {
			return;
		};
		spawn(async move {
			// `Nearest` on both axes: scroll the minimum amount, and never nudge the vertical axis.
			let _ = el
				.scroll_to_with_options(ScrollToOptions {
					behavior: ScrollBehavior::Smooth,
					vertical: ScrollLogicalPosition::Nearest,
					horizontal: ScrollLogicalPosition::Nearest,
				})
				.await;
		});
	});

	// Index of the tab being dragged out of this leaf (dimmed while dragging), if any.
	let dragged = match DRAG() {
		Some(d) if d.source == id => Some(d.index),
		_ => None,
	};

	rsx! {
		div { class: "leaf-pane",
			div {
				class: "leaf-tabbar",
				role: "tablist",
				"data-merged": merged,
				"data-inner-top": inner_top,
				// Lift this bar's stacking context above sibling panes' bars while its menu is open, so
				// the (fixed) menu isn't painted under an adjacent pane's tab bar (see `.leaf-tabbar`).
				"data-menu-open": menu_open(),
				// Toggles whichever sidebar is docked on the left (primary unless swapped); only on the
				// top-left bar, since that's the one that meets the left sidebar.
				if top_left {
					Button {
						class: "leaf-sidebar-toggle",
						variant: ButtonVariant::Ghost,
						size: ButtonSize::IconSm,
						"aria-label": "Toggle left sidebar",
						onclick: move |_| {
							let toggle = if SIDEBAR_SWAPPED() { SECONDARY_SIDEBAR_TOGGLE() } else { PRIMARY_SIDEBAR_TOGGLE() };
							if let Some(toggle) = toggle {
								toggle.call(());
							}
						},
						PanelLeft { size: "1rem" }
					}
				}
				// One context menu for the whole bar. The tablist is scroll-masked, and a mask clips its
				// whole subtree (fixed descendants included), so the menu can't live inside it — instead
				// each pill carries a trigger and the single `ContextMenuContent` sits outside the mask,
				// below. `display: contents` (see `.leaf-tab-cm`) keeps this wrapper boxless so the
				// tablist stays the bar's flex child.
				ContextMenu {
					class: "leaf-tab-cm",
					open: Some(menu_open()),
					on_open_change: move |v| menu_open.set(v),
					div {
						// `dragging` makes the pills' children pointer-transparent mid-drag so pointermove
						// coordinates stay relative to the pill (see the per-tab handler below).
						class: if DRAG().is_some() { "leaf-tablist dragging" } else { "leaf-tablist" },
						onpointerup: move |e: PointerEvent| {
							if DRAG().is_some() {
								e.stop_propagation();
								commit_drag();
							} else {
								press.set(None);
							}
						},
						// A fast drag can leave the bar before the move threshold registers on a tab;
						// promote here too so dragging a tab straight out still starts a drag.
						onpointerleave: move |_| {
							if DRAG().is_some() {
								return;
							}
							if let Some((idx, _, _)) = press() {
								*DRAG.write() = Some(TabDrag { source: id, index: idx, over: None });
								moved.set(true);
								press.set(None);
							}
						},
						for (i , tab) in tabs.iter().enumerate() {
							// Each pill is a trigger for the shared menu. The pill's `oncontextmenu` records
							// which tab was hit before the event bubbles to the trigger that opens the menu.
							context_menu::ContextMenuTrigger { key: "{tab.id.0}", class: "leaf-tab-cm",
								// The tab is the clickable pill; the close button lives inside it so the whole
								// pill (not just the label) switches tabs. It's a div, not a button, so the
								// close button can nest inside it.
								div {
									class: "leaf-tab",
									role: "tab",
									tabindex: 0,
									"aria-selected": if i == active { "true" } else { "false" },
									"data-dragging": if dragged == Some(i) { "true" } else { "false" },
									oncontextmenu: {
										let view = tab.view.clone();
										move |_| menu_target.set(Some((i, view.clone())))
									},
									onmounted: {
										let tab_id = tab.id.0;
										move |e: MountedEvent| {
											tab_els.write().insert(tab_id, e.data());
										}
									},
									onresize: move |e| {
										if let Ok(size) = e.get_border_box_size() {
											tab_size.set((size.width, size.height));
										}
									},
									onpointerdown: move |e: PointerEvent| {
										let c = e.client_coordinates();
										press.set(Some((i, c.x, c.y)));
										moved.set(false);
									},
									// Promote a pending press to a drag once it moves past the threshold, then mark
									// the slot before/after this tab and place the insertion line there.
									onpointermove: move |e: PointerEvent| {
										if DRAG().is_none() {
											let Some((idx, sx, sy)) = press() else {
												return;
											};
											let c = e.client_coordinates();
											if (c.x - sx).hypot(c.y - sy) <= DRAG_THRESHOLD {
												return;
											}
											*DRAG.write() = Some(TabDrag { source: id, index: idx, over: None });
											moved.set(true);
											press.set(None);
										}
										e.stop_propagation();
										let (tw, th) = tab_size();
										let el = e.element_coordinates();
										let cl = e.client_coordinates();
										let before = el.x < tw / 2.0;
										set_over(DropTarget::Bar(id, if before { i } else { i + 1 }));
										let left = cl.x - el.x;
										// Snap to the near edge; CSS nudges the line to the gap's center so both sides of a
										// gap land on the same point instead of two edges a gap apart.
										let (line_x, shift) =
											if before { (left, GapShift::Before) } else { (left + tw, GapShift::After) };
										set_hint(DropHint { x: line_x - 1.5, y: cl.y - el.y, w: 3.0, h: th, line: true, shift });
									},
									onclick: move |_| {
										if moved() {
											moved.set(false);
											return;
										}
										// A left-click on a tab dismisses an open menu (it sits inside the menu root,
										// so the outside-dismiss doesn't cover it) before switching tabs.
										menu_open.set(false);
										WORKSPACE.write().set_active(id, i);
									},
									onkeydown: move |e: KeyboardEvent| {
										let activate = match e.key() {
											Key::Enter => true,
											Key::Character(c) => c == " ",
											_ => false,
										};
										if activate {
											e.prevent_default();
											WORKSPACE.write().set_active(id, i);
										}
									},
									span { class: "leaf-tab-title",
										{
											let title = plugin_api::VIEWS
												.read()
												.get(&tab.view)
												.map_or_else(|| tab.view.clone(), |s| s.title.clone());
											rsx! { "{title}" }
										}
									}
									button {
										class: "leaf-tab-close",
										"aria-label": "Close tab",
										onclick: move |e: MouseEvent| {
											e.stop_propagation();
											WORKSPACE.write().close_tab(id, i);
										},
										X { size: "1rem" }
									}
								}
							}
						}
					}
					// Rendered outside the masked tablist so it isn't clipped. Its actions apply to
					// `menu_target` — the tab the open right-click landed on.
					ContextMenuContent { id: "leaf-tab-cm-menu",
						ContextMenuItem {
							class: "leaf-tab-cm-item",
							value: "close".to_string(),
							index: 0usize,
							on_select: move |_| {
								if let Some((idx, _)) = menu_target() {
									WORKSPACE.write().close_tab(id, idx);
								}
							},
							X { size: "1rem" }
							"Close"
						}
						ContextMenuItem {
							class: "leaf-tab-cm-item",
							value: "split-right".to_string(),
							index: 1usize,
							on_select: move |_| {
								if let Some((_, view)) = menu_target() {
									split_toward(id, Some(view), Edge::Right);
								}
							},
							PanelRight { size: "1rem" }
							"Split right"
						}
						ContextMenuItem {
							class: "leaf-tab-cm-item",
							value: "split-left".to_string(),
							index: 2usize,
							on_select: move |_| {
								if let Some((_, view)) = menu_target() {
									split_toward(id, Some(view), Edge::Left);
								}
							},
							PanelLeft { size: "1rem" }
							"Split left"
						}
						ContextMenuItem {
							class: "leaf-tab-cm-item",
							value: "split-down".to_string(),
							index: 3usize,
							on_select: move |_| {
								if let Some((_, view)) = menu_target() {
									split_toward(id, Some(view), Edge::Bottom);
								}
							},
							PanelBottom { size: "1rem" }
							"Split down"
						}
						ContextMenuItem {
							class: "leaf-tab-cm-item",
							value: "split-up".to_string(),
							index: 4usize,
							on_select: move |_| {
								if let Some((_, view)) = menu_target() {
									split_toward(id, Some(view), Edge::Top);
								}
							},
							PanelTop { size: "1rem" }
							"Split up"
						}
					}
				}
				Button {
					class: "leaf-tab-add",
					variant: ButtonVariant::Ghost,
					size: ButtonSize::IconSm,
					onclick: move |_| WORKSPACE.write().add_tab(id, NEW_TAB_VIEW.to_string()),
					Plus { size: "1rem" }
				}
				// Toggles whichever sidebar is docked on the right (secondary unless swapped); only on
				// the top-right bar, pushed to the far end.
				if top_right {
					Button {
						class: "leaf-sidebar-toggle leaf-sidebar-toggle-end",
						variant: ButtonVariant::Ghost,
						size: ButtonSize::IconSm,
						"aria-label": "Toggle right sidebar",
						onclick: move |_| {
							let toggle = if SIDEBAR_SWAPPED() { PRIMARY_SIDEBAR_TOGGLE() } else { SECONDARY_SIDEBAR_TOGGLE() };
							if let Some(toggle) = toggle {
								toggle.call(());
							}
						},
						PanelRight { size: "1rem" }
					}
				}
			}
			div { class: "leaf-content",
				if let Some(view) = &active_view {
					{render_view(view)}
				}
				// While a tab drag is in progress, the content area is a drop target: edges split the
				// pane, the center moves the tab in. The bar (above) handles slot insertion instead.
				if DRAG().is_some() {
					div {
						class: "pane-drop",
						onresize: move |e| {
							if let Ok(size) = e.get_border_box_size() {
								drop_size.set((size.width, size.height));
							}
						},
						onpointermove: move |e: PointerEvent| {
							let (w, h) = drop_size();
							let el = e.element_coordinates();
							let cl = e.client_coordinates();
							set_over(DropTarget::Pane(id, drop_zone(el.x, el.y, w, h)));
							set_hint(zone_rect(el.x, el.y, cl.x - el.x, cl.y - el.y, w, h));
						},
						onpointerup: move |e: PointerEvent| {
							e.stop_propagation();
							commit_drag();
						},
					}
				}
			}
		}
	}
}

/// Split `leaf` toward `edge`, duplicating `view` into the new pane. No-op if the leaf is empty.
fn split_toward(leaf: NodeId, view: Option<ViewId>, edge: Edge) {
	if let Some(view) = view {
		WORKSPACE.write().split(leaf, edge, view);
	}
}

/// Render a view id into its content element, looked up in the registry (`App::add_view`).
fn render_view(view: &ViewId) -> Element {
	match plugin_api::VIEWS.read().get(view) {
		Some(spec) => (spec.render)(),
		None => rsx! {
			div { class: "view-missing", "View “{view}” is unavailable." }
		},
	}
}
