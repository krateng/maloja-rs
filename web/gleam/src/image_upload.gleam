import plinth/browser/event
import plinth/browser/document
import plinth/browser/element
import bindings_dom

pub fn setup_listener() -> Nil {
  let artwork_form = document.query_selector("#top_image_form")
  let input_element = document.query_selector("#top_image_form_image")
  case artwork_form {
    Error(_) -> Nil
    Ok(el) -> {
      element.add_event_listener(el, "dragover", fn(ev) { event.prevent_default(ev) })
      element.add_event_listener(el, "dragenter", fn(ev) { event.prevent_default(ev) })
      element.add_event_listener(el, "drop", set_upload_file)
      Nil
    }
  }
  case input_element {
    Error(_) -> Nil
    Ok(el) -> {
      element.add_event_listener(el, "change", submit_upload)
      Nil
    }
  }
}

fn set_upload_file(ev: event.Event(a)) -> Nil {
  event.prevent_default(ev)
  let input = document.get_element_by_id("top_image_form_image")
  case input {
    Error(_) -> Nil
    Ok(input) -> {
      let result = bindings_dom.take_dropped_file(input, ev)
      case result {
        // change via code doesnt trigger the normal change event
        True -> submit_upload(ev)
        False -> Nil
      }
      Nil
    }
  }
}

fn submit_upload(_ev: event.Event(a)) -> Nil {
  let artwork_form = document.query_selector("#top_image_form")
  case artwork_form {
    Error(_) -> Nil
    Ok(form) -> {
      element.set_attribute(form, "aria-busy", "true")
      bindings_dom.submit_form(form)
    }
  }
}
