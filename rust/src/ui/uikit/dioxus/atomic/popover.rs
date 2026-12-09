use dioxus::prelude::*;

use crate::{
	cn,
	ui::uikit::{
		core::{popover_placement, popover_shift},
		dioxus::{
			POPOVER_CONTENT, Slot,
			primitives::{Controllable, DismissableLayer, Side, use_controllable, use_dismissable_layer},
		},
	},
};

#[component]
pub fn Popover(open: Option<bool>, #[props(default)] default_open: bool, on_open_change: Option<EventHandler<bool>>, children: Element) -> Element {
	let state = use_controllable(open, default_open, on_open_change);
	let layer = use_dismissable_layer(state.get(), move |_| state.set(false));
	use_context_provider({
		let layer = layer.clone();
		move || PopoverCtx { open: state, layer }
	});
	// dep-light: inline positioning + backdrop; no portal/floating — see README Limitations
	rsx! {
		div {
			class: "relative inline-block",
			onkeydown: move |e| {
				layer.on_keydown(&e);
			},
			{children}
		}
	}
}

/// `aria_label` names a trigger that holds only a glyph: the kit has no
/// `asChild`, so an icon trigger cannot borrow the name of an `IconButton`.
#[component]
pub fn PopoverTrigger(#[props(default)] class: String, aria_label: Option<String>, children: Element) -> Element {
	let ctx = use_context::<PopoverCtx>();
	let open = ctx.open.get();
	rsx! {
		button {
			r#type: "button",
			class,
			"data-slot": Slot::PopoverTrigger.as_str(),
			"aria-label": aria_label,
			"aria-expanded": if open { "true" } else { "false" },
			onclick: move |_| ctx.open.set(!ctx.open.get()),
			{children}
		}
	}
}

/// Optional anchor for API parity with the TS `PopoverAnchor`. Inline placement
/// makes it a passive marker (the content positions against the wrapper).
#[component]
pub fn PopoverAnchor(#[props(default)] class: String, children: Element) -> Element {
	rsx! {
		div { class, "data-slot": Slot::PopoverAnchor.as_str(), {children} }
	}
}

/// `align` pins the panel's edge to the trigger's: `start` is the left edge,
/// `end` the right, anything else centres it. A panel that would cross the
/// viewport's side is then shifted back inside it, measured once it mounts.
///
/// `role` and `aria_labelledby` are for content that is a dialog of its own,
/// such as a form: the TS port forwards them as plain props.
#[component]
pub fn PopoverContent(
	#[props(default)] side: Side,
	#[props(default = String::from("center"))] align: String,
	role: Option<String>,
	aria_labelledby: Option<String>,
	#[props(default)] class: String,
	children: Element,
) -> Element {
	let ctx = use_context::<PopoverCtx>();
	if !ctx.open.get() {
		return rsx! {};
	}
	let cls = cn!(POPOVER_CONTENT, popover_placement(&align), class);
	let layer = ctx.layer.clone();
	let mut viewport = use_signal(|| None::<std::rc::Rc<MountedData>>);
	let mut shift = use_signal(|| (!cfg!(all(target_arch = "wasm32", feature = "wasm"))).then_some(0.)); // off the web, dioxus-ssr never mounts: placed as `align` says
	let mut panel = use_signal(|| None::<std::rc::Rc<MountedData>>);
	// hidden while measured, a field asking for focus couldn't take it as it mounted
	use_effect(move || {
		if shift().is_none() {
			return;
		}
		#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
		{
			use web_sys::wasm_bindgen::JsCast as _;
			let panel = panel.peek().clone().expect("measured once mounted");
			let el = panel.downcast::<web_sys::Element>().expect("dioxus-web mounts a web_sys::Element");
			if let Some(field) = el.query_selector("[autofocus]").expect("a valid selector") {
				field.unchecked_into::<web_sys::HtmlElement>().focus().expect("an element takes focus");
			}
		}
	});
	rsx! {
		div {
			class: "fixed inset-0 z-40",
			onmounted: move |e| viewport.set(Some(e.data())),
			onclick: move |_| layer.on_outside(),
		}
		div {
			style: match shift() { Some(dx) => format!("visibility: visible; transform: translateX({dx}px)"), None => "visibility: hidden; transform: none".into() },
			onmounted: move |e| async move {
				panel.set(Some(e.data()));
				let view = viewport.peek().clone().expect("the backdrop mounts before the panel after it");
				let (Ok(view), Ok(panel)) = (view.get_client_rect().await, e.data().get_client_rect().await) else {
					shift.set(Some(0.)); // a renderer without layout: placed as `align` says
					return;
				};
				shift.set(Some(popover_shift((panel.min_x(), panel.max_x()), (view.min_x(), view.max_x()))));
			},
			role,
			"aria-labelledby": aria_labelledby,
			class: cls,
			"data-slot": Slot::PopoverContent.as_str(),
			"data-state": "open",
			"data-side": side.as_ref(),
			"data-align": align,
			{children}
		}
	}
}

#[derive(Clone)]
struct PopoverCtx {
	open: Controllable<bool>,
	layer: DismissableLayer,
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::uikit::dioxus::test_util::render;

	#[test]
	fn align_pins_the_panel_to_a_trigger_edge() {
		fn start() -> Element {
			rsx! { Popover { default_open: true, PopoverTrigger { "open" } PopoverContent { align: "start", "panel" } } }
		}
		fn end() -> Element {
			rsx! { Popover { default_open: true, PopoverTrigger { "open" } PopoverContent { align: "end", "panel" } } }
		}
		fn centred() -> Element {
			rsx! { Popover { default_open: true, PopoverTrigger { "open" } PopoverContent { "panel" } } }
		}
		let (start, end, centred) = (render(start), render(end), render(centred));
		assert!(start.contains("left-0"), "{start}");
		assert!(!start.contains("-translate-x-1/2"), "{start}");
		assert!(end.contains("right-0"), "{end}");
		assert!(!end.contains("-translate-x-1/2"), "{end}");
		assert!(centred.contains("left-1/2"), "{centred}");
		assert!(centred.contains("-translate-x-1/2"), "{centred}");
	}

	#[test]
	fn closed_by_default_hides_content() {
		fn app() -> Element {
			rsx! {
				Popover {
					PopoverTrigger { "open" }
					PopoverContent { "panel" }
				}
			}
		}
		let html = render(app);
		assert!(html.contains("data-slot=\"popover-trigger\""), "{html}");
		assert!(!html.contains("panel"), "content hidden while closed: {html}");
		assert!(html.contains("aria-expanded=\"false\""), "{html}");
	}

	#[test]
	fn default_open_reveals_content() {
		fn app() -> Element {
			rsx! {
				Popover { default_open: true,
					PopoverTrigger { "open" }
					PopoverContent { "panel" }
				}
			}
		}
		let html = render(app);
		assert!(html.contains("data-slot=\"popover-content\""), "{html}");
		assert!(html.contains("panel"), "{html}");
		assert!(html.contains("data-state=\"open\""), "{html}");
		assert!(html.contains("data-side=\"bottom\""), "{html}");
		assert!(html.contains("aria-expanded=\"true\""), "{html}");
	}
}
