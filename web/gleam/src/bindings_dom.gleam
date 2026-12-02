import plinth/browser/element.{type Element}
import plinth/browser/event.{type Event}

@external(javascript, "./bindings_dom_ffi.mjs", "takeDroppedFile")
pub fn take_dropped_file(input: Element, ev: Event(a)) -> Bool

@external(javascript, "./bindings_dom_ffi.mjs", "submitForm")
pub fn submit_form(input: Element) -> Nil
